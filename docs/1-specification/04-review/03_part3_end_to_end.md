# Part III — The system end to end

*Chapters 20–23: the execution chain end to end · the terminal workspace · sessions and the journal · the agent surface*

**What this part answers.** the system as it runs: the twelve stages of one request from entry to undo, the workspace the person works in (panes, bars, find, glyphs, themes, motion), what is recorded and how it is queried, and the agent's turn end to end.

**Boundary.** Narrative and interface, not mechanism. The algorithms are Part IV; the components' contracts are Part II.

**Commentary.** Read chapter 20 first: it is the one place where the parts meet, and the stage table says which chapter answers each row.

---


## 20. The execution chain, end to end

> **In brief** — *Concept:* one request walked through the twelve stages from entry to undo, then a table of what each component provides, assumes and enables, and the failure paths · *Basis:* the rounds 6–12 synthesis; the paragraph is the integration view · *Stance:* the sentence and the typed call meet in the middle at one chain structure · *Implementation:* the stage table is the map; Part IV is the algorithm behind each row · *Edges:* the cost model is a proposal (§27.14)

Part II described the pieces each on its own terms. This chapter walks one request through all of
them, in order, naming at every step what enters, what leaves, which component owns it and what
the step exists to make possible. It is the integration view; the algorithms are Part IV, the
interfaces Part II §17 and the workspace §21.

### 20.1 The twelve stages

| # | Stage | Input | Output | Owner | Makes possible |
|---|---|---|---|---|---|
| 1 | **Entry** | a sentence (`?`), a typed call, a contract, an MCP tool call, a cron hit | a request with a client identity, session and mode | frontend (§17) | one door per surface, one state |
| 2 | **Understanding** | text (optional) | intent record: goal, objects, destination, constraints, success, fallback; or `unparsed` | intent (§15.1–15.2) | a checkable request; the model, if present, only here |
| 3 | **Slot skeleton** | intent fields | chain skeleton with typed slots (enum, path, glob, type, date, tool, lang, …) | top-down (§14.2) | knowing what is missing before anything runs |
| 4 | **Grounding the nouns** | slots with phrases | candidates per slot: cells, paths, types, expressions, with provenance | graph + candidates (§14.6) | "recent" = 7 days; "photos" = `public.image`; "my archive" = `~/Pictures/archive` |
| 5 | **Candidate resolution** | candidates, constraints | filled / ambiguous / unresolved per slot; constraints applied (specificity, deny, inheritance) | §14.4 | silence only when the set is a singleton |
| 6 | **Capability resolution** | verbs and object types | capability ids with providers: present binaries, else catalogue candidates | toolcards (§11.3) | "dedupe" finds `fclones` or `rmlint`, not a name |
| 7 | **Acquisition (if needed)** | a capability with no provider | an `ensure` node: install plan, preview, uninstall | §5.2, §11.6 | a missing tool is a step, not a failure |
| 8 | **Chain construction** | filled slots, capabilities, rules | node DAG: `enumerate → act → verify → report`, with pre/postconditions, dry-run, undo, evidence budget | §27 | a plan that can be inspected before it exists as effects |
| 9 | **Contract** | the DAG | envelope: id, idem_key, mode, priority, wait, satisfiable, rollback | §16.2 | a wire format any frontend can send, any daemon can check |
| 10 | **Arbitration & execution** | contract | jobs, leases on write sets, streamed progress, result chain | §28 | safe concurrency; blocking instead of clobbering |
| 11 | **Verification** | result chain, postconditions | each node `ok`/`failed`/`uncertain`; the report | §15.6 | the difference between "ran" and "worked" |
| 12 | **Record & undo** | txn record | `txn.<id>` linking intent, contract, jobs, commits, snapshots, audit, journal; `~undo` | §15.9, §22, §24.6 | everything can be explained and reversed |

### 20.2 The same walk, in words

*Entry and understanding.* A sentence arrives at the `?` prompt; `intent.plan` is called. The
parser — grammar first, then the optional small model — produces an intent record. Nothing has
been resolved, let alone executed. If the sentence was already typed as a chain (`fs.move …`),
stages 2–4 are skipped and the typed arguments are the filled slots.

*Skeleton and grounding.* The skeleton is the shape of a chain for the verbs it recognised:
`move` needs a source, a destination, a selector. Each slot has a kind; each kind has a resolver:
`path` from `fs` and `ctx.history`; `type` from the merged type records; `date` from a small
grammar ("recent", "last week", "since Monday") mapped to an absolute range shown in the
dry-run; `tool` from the capability table then the catalogue; `lang` from the `dev.lang.*` cells.
Grounding is where the machine's own state enters: the user's `~/Downloads` has fourteen
matching photos *on this host*, and the plan says so.

*Capabilities and acquisition.* Verbs map to capability ids. A capability resolves to providers:
binaries with a tool card, shell builtins, graph routines (pure Rust functions in the daemon:
`fs.copy`, `json.format`, `archive.tar`), or catalogue entries if nothing present can do it. If a
provider must be installed, an `ensure` node is added at the front; the dry-run shows the
install and its size (§11.6), and the rest of the plan is marked "pending acquisition".

*Chain, contract, arbitration.* The DAG is fixed up with the universal stages every chain
carries: `enumerate` (with a bound), `act`, `verify`, `report`, and `undo` metadata per node. It
becomes a contract with `mode: dry-run` first. The dry-run is two things at once: the argv each
tool would receive (with the tool's own dry-run flag where one exists) and the authoritative
change list (paths created, moved, bytes written). Confirmation sends the same contract with
`mode: apply`; the daemon arbitrates against running contracts' write sets, leases the
destinations, and schedules (§28).

*Execution, verification, record.* Each node is a job with a timeout, retry policy and output
capture. Postconditions are evaluated by routines on the result, not by asking the tool:
counts before and after, hashes, the existence of the destination. `uncertain` is a first-class
outcome. The result chain mirrors the contract; the transaction records everything; the session
journal gets its preamble and its steps; `~undo` re-applies the undo of each node in reverse
through the same gate.

### 20.3 What each component enables, assumes, provides

| Component | Provides | Assumes | Enables |
|---|---|---|---|
| graph & cells (§7) | addresses, provenance, epochs | adapters resolve live state | everything downstream by reference |
| language (§8) | typed expressions over cells | the grammar of §8.1 | plans written by hand, tests, scripts |
| write gate (§24) | validated atomic reversible writes | parsers per format | "undo" being true, not hoped |
| recall (§25) | fused discovery into cards | an index, a model tier | finding what you did not name |
| planes (§10) | per-plane environment truth | launchd/systemd/shell sources | explaining any variable |
| toolchains (§11) | named enablement layers, tool cards | managers present or installable | deterministic argv |
| domains (§12) | curated toolsets, languages | first-need consent | a working dev environment on request |
| knowledge seeds (§13) | types, catalogues, classifications | build-time pipeline | candidates before a query |
| top-down (§14) | skeleton and slots | intent records | the sentence as a typed request |
| intent (§15) | intent records, pipeline, txn | stages 1–14 | the natural-language door |
| contract (§16) | a wire format, modes, result chain | arbitration | agents and TUIs on one protocol |
| interfaces (§17) | MCP tools, CLI, schema | the contract | parity (P3) |
| service (§18) | supervision, updates, the daemon segment | the OS managers | always-on, non-interrupting |
| security (§19) | tokens, grants, containment, audit | the trust boundary | an agent that cannot exceed its grant |

### 20.4 The paths that do not succeed

The design names the failure modes because they are where a system like this loses trust:

- **Unparsed** (stage 2): the sentence does not produce a skeleton. The answer is the closest
  plans by recall, and "say it as: …" examples — never a shell string invented on the spot.
- **Ambiguous** (stage 5): two candidates survive. The popup (or an agent's `alternatives[]`)
  settles it; Enter never accepts a guess.
- **No capability** (stage 6): no provider, no catalogue candidate. The report says what is
  missing and what *would* do it, with sizes and licences.
- **Refused** (stage 12/24): the write is denied by a gate rule (managed file, deny path, grant).
  A refusal is a result, not an error: it names the rule and the owner.
- **Blocked** (stage 10): another contract holds the write set. The contract waits, shows the
  holder and the lease, and proceeds when freed.
- **Uncertain** (stage 11): the node ran; the postcondition cannot be evaluated. No retry by
  default; a report that says exactly what could not be checked.
- **Interrupted** (any stage): client gone, daemon restarted, machine slept. The contract is
  keyed; a returning client watches from its cursor; the daemon decides completion from
  postconditions, not from what the client saw.

### 20.5 What the integrated view shows

Three properties only appear when the stages are laid end to end. First, **the sentence and the
typed call meet in the middle**: both produce a skeleton with slots and a DAG, so an agent that
can speak the language needs no model, and a person who cannot remember the path needs no
language. Second, **acquisition is never special**: a install is a node in the same chain, with
the same dry-run, the same undo and the same record (§20.1 stage 7), which is why "install it and
do the thing" is one transaction. Third, **verification is what makes the chain a chain rather
than a sequence**: every node names what it should have achieved, which is what lets a run be
judged after an interruption, and what makes `uncertain` distinguishable from success or failure.


## 21. The terminal workspace (new in v0.3, from C16–C23)

> **In brief** — *Concept:* the terminal workspace: its commitments, geometry and focus, keys and passthrough, four pane kinds, hosting external TUIs, micro-panes, the two bars, themes, the find modal, physics, progress, discoverability, glyphs and borders, metric widgets, the submission echo, depth, the pointer, fonts and themes, motion · *Basis:* C16–C23, C24–C38, C42–C55; six research annexes (tui-paradigms, visual-language, metric-widgets, depth-and-mouse, fonts-and-themes, terminal-motion-status) · *Stance:* keyboard first, mouse included; depth is tonal not shadowed; glyphs degrade by tiers; motion serves change · *Implementation:* ratatui + crossterm with a braille glyph tier and a differential renderer; mouse via `?1000h?1002h?1006h` · *Edges:* the second view (Q41) and the Q40 grid holding remain open

This chapter describes what a person sees and does: the window that opens when the program starts.
It exists because round 2 was almost entirely about it — that user-facing tools are worth keeping
(C16), that they should run *inside* the workspace (C17), that multiplexing must cost the user
nothing (C18), and that the screen should volunteer what is happening (C19–C22). A research annex
(`../02-research/tui-paradigms.md`) is behind every recommendation here; claims that rest on it say
so.

### 21.1 What the workspace is, and the commitments it keeps

The workspace is a **view of the graph**. A pane shows a cell, a projection of cells (a listing, a
table, a diff, a recall card), a job, or a hosted program. It holds no fact of its own: what it
shows can always be asked for in the language and answered the same way by an agent.

Six commitments; each is a requirement or an NFR in §B–§C and a design decision in §E.

| # | Commitment | Why |
|---|---|---|
| W1 | **Zero-config first.** Every key, pane, segment, theme and trigger has a working default; the user's file overrides it. A first run with no config is a complete experience | C18: any setup step is a barrier; tmux's barrier is its config, not its features |
| W2 | **Nothing is sidelined.** The best tool for the job is in the workspace whether it speaks JSON or only has a good screen (§7.7 roles) | C16 |
| W3 | **Native in behaviour, not in imitation.** Hosted programs keep their own look and keys; what we give them is the workspace — focus, saving, resizing, theming, the bar | C22: "as if they are native … (not in appearance sense)" |
| W4 | **Quiet by default.** No focus stealing, no updates when idle, no counters that tick with nothing to say | C19, C22 |
| W5 | **Everything visible is attributable.** A pane's header names what it shows, where it came from and whether it is live, stale, masked or unmanaged | §9, §19.10 |
| W6 | **Honest about the terminal.** Capabilities are probed and degraded: truecolor → 256 → 16, graphics refused or handed over, mouse optional, `NO_COLOR` respected | C22; §21.8 |

Layout at a glance:

```
┌─ top bar ─────────────────────────────────────────────────────────────────────┐  ← environment
├──────────────────────────────┬────────────────────────────────────────────────┤
│ view pane                    │ host pane      lazygit          [relay ●]      │
│ fs.~/.config/fish            │                                                │
│  ├─ config.fish        142 B │   (the program's own screen, framed)           │
│  ├─ conf.d/           4 files│                                                │
│  └─ fish_variables     1.2 KB│                                                │
├──────────────────────────────┴────────────────────────────────────────────────┤
│ prompt  ❯ comp.fish.layers                                                    │  ← input (always)
├───────────────────────────────────────────────────────────────────────────────┤
│ ⠋ running pueue 3 · load 1.4 · idx lag 2 s · fish · nix             12:04:31   │  ← activity
└───────────────────────────────────────────────────────────────────────────────┘
```

### 21.2 Geometry, layers, focus (D31)

Four layers, in z-order: **bars** (top and bottom, fixed), the **pane grid** (a binary split tree
of panes), the **dock** (micro-panes, §21.6), and **overlays** (find modal §21.9, editor, palette,
jobs sheet, help, confirm).

- **The grid** is a binary tree: a node is either a leaf (a pane) or a split (horizontal or
  vertical) with two children and a ratio. Default split is 50/50; the ratio is the only thing a
  drag changes. Minimum pane size is 20×4; a split whose child would go below that refuses to move
  (the border flashes, no layout change).
- **The prompt is a pane** (kind `input`) and takes part in Tab cycling. It is the only pane whose
  content is a command in our grammar — everything else is a view.
- **Focus** is one pane. Focus is shown by the border colour *and* a `●` glyph in the header (W6:
  never colour alone). `Tab` moves in reading order; directional keys move by adjacency — the
  neighbour is the pane whose edge is nearest in that direction, not a fixed we/they order.
- **Zoom** (`Alt+z` or palette) makes the focused pane occupy the grid without destroying the tree;
  any focus change or the same key restores it.
- **Layout is state, not session**: the tree, the ratios and each pane's cell path are written to
  `~/.local/state/codex/workspace.toml` on change (debounced 500 ms) and restored at start; a pane
  whose cell no longer resolves opens on its nearest surviving ancestor, never blank.
- **Bars** are one row each; if the terminal has fewer than 12 rows, the top bar is dropped and the
  bottom bar collapses to the state segment. Overlays may cover the grid but never the bars (the
  bottom bar is where a modal's key hints live).

This is deliberately *not* tmux behind a curtain (C17's "not necessarily tmux"): there is no server
socket to configure, no session to attach to, and no prefix to learn. tmux's control mode remains an
option for one program at a time (`host.tmux`, §21.5), not the substrate.

### 21.3 Keys, focus and passthrough (C18, D33)

The rule that makes zero-config possible: **a key means what it means in the focused program unless
the program cannot sensibly claim it.** Globals are the small, reservable set below.

| Keys | Scope | Action |
|---|---|---|
| `Tab` / `Shift+Tab` | native panes and the prompt | next / previous pane (reading order) |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | everywhere | next / previous pane — inside a host pane, where `Tab` belongs to the program |
| `Alt+h j k l` | everywhere | focus the pane to the left / below / above / right |
| `Ctrl+←↑↓→` | everywhere | same, as an alias (where the terminal delivers it, §21.3.1) |
| `Alt+Shift+h j k l` | workspace | move the focused border (resize); `Ctrl+Shift+←↑↓→` as alias |
| `Alt+z` | workspace | zoom / unzoom the focused pane |
| `Ctrl+C` | host pane | sent to the program (its SIGINT), always |
| `Ctrl+C` | prompt | cancel the line; on an empty line, step focus back |
| `Ctrl+F` | everywhere | the find modal (§21.9) |
| `Ctrl+Space` | everywhere | recall palette (as in §17.7) |
| `Ctrl+Shift+P` | everywhere | command palette (every action by name) |
| `Ctrl+Shift+J` | everywhere | the jobs sheet (§21.11) |
| `Ctrl+Shift+O` | host pane | hand this pane over to the full terminal (§21.5), and back |
| `Ctrl+\` | everywhere | quote the next key literally — the escape hatch for any stolen key |
| `Ctrl+g` | everywhere | lock: every key, globals included, passes to the focused program; press again to unlock |
| `?` | prompt | help for where you are (§21.12) |
| `Esc` | overlay | close the top overlay; otherwise focus the prompt |
| `Ctrl+Shift+Q` | everywhere | leave the workspace (asks once if jobs or unsaved edits exist) |

Notes on the design:

- **No prefix key by default — and a prefix when the terminal insists on one.** tmux's `Ctrl+b`
  (zellij's `Ctrl+g`, screen's `Ctrl+a`) exists because a terminal program cannot otherwise
  distinguish its own chords from the programs it runs. We avoid that by default: the global set is
  chosen to be keys that shells and TUIs almost never bind for themselves (the Alt layer,
  `Ctrl+Tab`), and `Ctrl+\` is the universal escape hatch. But the research (tui annex §A.2) found that
  no Alt-based map is universally deliverable: **macOS Mission Control owns `Ctrl+arrows`** and never
  delivers them; **Terminal.app sends `CSI A` for Ctrl+Up and has Option ≠ Meta by default**; kitty
  defaults `macos_option_as_alt = no`; VS Code catches `Ctrl+F`/`Ctrl+P` unless configured.
  So: a startup probe (kitty-keyboard query, then an Alt-delivery test) runs once; if it fails, the
  first run offers the `Ctrl+b` prefix preset with the same second keys, and `Ctrl+g` locks the
  workspace either way, so nothing is ever unreachable. The probe result is stored in config and
  re-testable with `codex tui --probe-keys`.
- **`Tab` is intentionally not global inside host panes.** `Tab` completes in shells, `htop`, `tig`,
  `yazi`; stealing it would be the first thing a user curses. It switches panes where we own the
  pane (prompt, native views) and `Ctrl+Tab`/`Alt+hjkl` always do (tui annex §A).
- **Passing `Ctrl+C` through is a requirement, not a courtesy** (R47): the interrupt must reach the
  program even while a micro-pane or a bar is redrawing.
- **Mouse** is optional: click to focus, wheel scrolls a native pane or a host pane's scrollback
  (or is forwarded when the program enabled reporting), dragging a border resizes, `Alt+click` sends
  a click to the program as a mouse event. With no mouse, every action above has a key or a palette
  entry.
- **Legacy presets** ship as data: `keymap = "tmux"` (prefix `Ctrl+b`, `%`/`"` split, `o` next,
  `h/j/k/l` sized) and `keymap = "zellij"` for muscle memory; the default preset is `codex`.

#### 21.3.1 What the terminal actually delivers

A terminal does not send "Alt+h": it sends `ESC h`. It does not send "Ctrl+←": most modern terminals
send `CSI 1;5D` (xterm modifier parameter 5 = Control), and **some never send it at all** — macOS
Mission Control owns `Ctrl+arrows` system-wide; Terminal.app sends `CSI A` for Ctrl+Up and needs a
manual keyboard mapping for the rest; kitty defaults `macos_option_as_alt = no`; VS Code forwards
`Ctrl+←/→` but catches `Ctrl+F`/`Ctrl+P`/`Ctrl+T` unless told otherwise (tui annex §A.2). That is why
`Alt+hjkl` is primary, `Ctrl+arrows` an alias that appears only when the startup probe sees the
sequence arrive, and the prefix preset (or `Ctrl+g` lock) is the fallback when it does not.
Terminals that honour the *kitty keyboard protocol* (kitty, foot, WezTerm, Ghostty, iTerm2, Windows
Terminal) report modifiers explicitly and separate `Ctrl+I` from `Tab` — the key encoder uses that
when it is negotiated, which is also what makes `Ctrl+Tab` reliable there. Legacy encoding cannot
tell `Ctrl+I`/Tab, `Ctrl+M`/Enter or `Ctrl+[`/Esc apart; the protocol is the only fix.
`Ctrl+arrows` being unavailable is not a defect to work around silently — it is a question (Q19) and
the reason for three paths: Alt keys, the prefix preset, and the palette.

### 21.4 Panes are of four kinds

| Kind | Shows | Source | Focusable |
|---|---|---|---|
| **view** | a cell's children, a table, a recall card, a value's facets | the graph (resolved in the session worker, §4.2) | yes |
| **host** | an external program's own screen (§21.5) | a pty | yes |
| **micro** | one live subject: ports of a PID, IO on a device, a search's progress (§21.6) | a trigger rule + the graph | only when pinned |
| **input** | the prompt, one line, with ghost completion | the grammar | yes |

Every pane has a one-row header unless it is bare (a user setting, default off):

```
 fs.~/.config/fish · 9 children            [live ●] [◈ 142 B]
 comp.fish                                 [6 surfaces] [@stale 2 s]
 lazygit (relay)                           [●] [unmanaged] [exit 0]
 ports · node (pid 51233)                  [micro] [pin] [×]
```

Badges are data, not decoration: `live`/`@stale` from the epoch (§9.5), `@secret` masked, `unmanaged`
from §19.10, `relay`/`handover` from §21.5, `exit n` from the last run, `◈` when a pane is zoomed.

### 21.5 Hosting external TUIs (C17, D32)

The rule from §7.7 step 2 stands — **a TUI is never spawned to answer a value query.** Hosting is
the opposite situation: the program's own screen *is* the answer the human wants. Two modes, one
pane type, a registry that picks per tool.

#### 21.5.1 Relay (default)

```
 ┌ pane (w × h) ──────────────────────────────┐
 │ header row (1)                             │
 │ inner grid (w × h−1) ← the program's screen│
 └────────────────────────────────────────────┘
        ▲ rendered from an emulator model           ▲ bytes in
        │ parse → damage rows → ratatui buffer      │ key events, paste, mouse
   ┌────┴─────────┐                            ┌────┴─────────┐
   │ pty (master) │◄────────── output ─────────│ child (slave)│
   └──────────────┘                            └──────────────┘
```

1. **Spawn.** A pty pair per pane via `portable-pty` (`openpty` + `setsid` + `TIOCSCTTY`; the child
   gets a controlling terminal and its own session). The child's window size is the pane's *inner*
   grid via `TIOCSWINSZ`, not the terminal's: the pane's chrome is a border of one column each side
   and a one-row title, so `cols = max(2, w − 2)`, `rows = max(1, h − 2)`; `LINES`/`COLUMNS` agree.
   Environment: `TERM=xterm-256color`, `COLORTERM=truecolor` when we can render it,
   `TERM_PROGRAM=codex`, and the user's env otherwise — with `@secret` values stripped (§19.10).
   The `TERM` claim is a contract: if we advertise it, we honour it (tui annex §K.7).
2. **Model.** Output is parsed by a VT emulator — `alacritty_terminal` (scrollback, reflow, two
   screens, hyperlinks, mode bits, and messages written back to the pty) behind our own ratatui
   `Widget`; `vt100` was rejected because it cannot answer device queries, which makes programs
   that ask hang (tui annex §K.2). The model is a cell grid per screen buffer (main and alternate),
   attributes, cursor, scroll region, modes. Modes that matter are tracked because behavior depends
   on them: alt screen (1049), auto-wrap (7), application cursor keys (DECCKM, 1), bracketed paste
   (2004), mouse reporting (1000/1002/1003 with SGR 1006), focus events (1004), cursor visibility
   (25), insert/overwrite (4), cursor shape (DECSCUSR), synchronized output (2026 — without it a
   full-screen repaint tears). Scrollback exists only for the main screen (Q23).
   **Replies are part of the model**: DA1, DSR/CPR and XTGETTCAP answers must be written back into
   the child's pty, or the program waits forever for a terminal that already answered.
3. **Render.** Damage rows are copied to a ratatui buffer with their styles; the buffer is drawn
   with the rest of the frame, so the pane needs no separate terminal. Style mapping (SGR → our
   theme) is the only place where the hosted program's colours meet ours (§21.8).
4. **Input.** A `KeyEvent` becomes the bytes the program expects *given the current modes*: `ESC [`
   vs `ESC O` for arrows under DECCKM; `Ctrl+C` → `^C`; paste as a bracketed paste when 2004 is on,
   else raw; mouse events as the SGR sequence when reporting is on; focus in/out as `CSI I`/`CSI O`
   when 1004 is on.
5. **Resize.** The pane's inner size changes → `TIOCSWINSZ` → the kernel sends `SIGWINCH`. Debounced
   at 30 ms, coalesced, never more than one ioctl per frame. If the program does not repaint after
   a SIGWINCH (a handful don't), the model keeps the old grid and the pane shows a one-line hint
   "resized — press Ctrl+L".
6. **Exit.** The pty closes; the modes the child set are dropped with it and ours are re-asserted
   (a child that died while in mouse-reporting mode must not leave the terminal sending mouse
   events); the last screen stays frozen in the pane with `exit n` in the header (frozen, focusable,
   scrollable, closeable). A clean exit can close the pane automatically if the preference is set.

**What relay cannot do, and refuses rather than fakes:**

| Capability | Relay policy | Why |
|---|---|---|
| 256 / truecolour, Unicode, wide chars, combining marks | yes | the model is a cell grid with styles |
| mouse reporting, drag, wheel | yes (§21.5.1.4) | sequences are reconstructible |
| bracketed paste | yes | mode is tracked |
| focus events | yes | mode is tracked |
| window title (OSC 0/2) | mediated: becomes the pane header, not the terminal title | that would be a second writer to the tab title |
| hyperlinks (OSC 8) | passed through as-is where the terminal supports them | we keep them in the model |
| clipboard write (OSC 52) | **mediated** by policy: allowed, refused, or written through our own clipboard call | blind OSC 52 is a leak vector; §19.5 |
| notifications (OSC 9 / 777 / 99) | mediated: become a toast and a bar badge | the program does not know we are a pane |
| bell | mediated: optional visual flash | |
| sixel / kitty graphics / iTerm inline images | **refused** → offer handover | a graphics image is placed by the terminal, at the terminal's cursor; the relay does not own that (Q24) |
| `TERM`-dependent features (it reads `$TERM`) | announced truthfully (`xterm-256color`, not `tmux-256color`) | a program that asks for what we cannot render must see the real answer |
| job control — the child suspending itself (Ctrl+Z → SIGTSTP) | forwarded when the program asks for it, but *suspend* is not offered: a pane has no parent shell to `fg` it; the pane's "stop" is a palette action that sends SIGSTOP/SIGCONT | |

#### 21.5.2 Handover (fallback and alternative)

Some programs are better served by owning the terminal. Handover is plain and total, and it is the
answer whenever relay is unsure:

1. Save our terminal state: termios, cursor visibility, alternate screen, mouse mode, title.
2. Leave the alternate screen and reset the modes our UI installed; show cursor; `tcsetattr` back to
   the saved termios with `TCSADRAIN` — `TCSAFLUSH` would throw away input the user already typed
   (tui annex §K.5).
3. Spawn the program on the *real* terminal (stdin/stdout/stderr inherited; its own process group
   made foreground with `tcsetpgrp`, so `Ctrl+C`/`Ctrl+Z` and job control work natively) and **wait**.
   Never `exec`: a successful `exec` makes restoring our UI impossible.
4. Wait. Our UI is suspended but its state (pane tree, scrollback, jobs) is untouched.
5. Restore everything from the saved state, re-enter the alternate screen, force a full repaint,
   report the exit in the pane header.

The guard is the requirement (NFR22): one RAII object owns the save/restore, and restore also runs
from a `SIGTERM`/`SIGHUP` handler and the panic hook. If any of those fail, the fallback is the
terminal's own "reset" — documented in the help.

Handover is also a *verb*: `Ctrl+Shift+O` on any relay pane hands the same program over and back
(same process, re-attached) — so a user can enlarge a pane to full screen, or answer "this tool
needs graphics — hand over?" with a key.

#### 21.5.3 The host registry

Per-tool policy is data, in `~/.config/codex/hosts.toml`, shipped with ~40 entries:

```toml
[host.lazygit]
mode   = "relay"           # relay | handover | auto
mouse  = true              # the program uses mouse reporting: our wheel belongs to it
alt_screen = true
min_size = [80, 24]        # below this the pane refuses the program and says so

[host.tmux]
mode   = "handover"        # it needs a real tty for its own server/client job control
reason = "nested multiplexers need the terminal"

[host.fresh]
mode = "auto"              # try relay; if it exits < 300 ms with status != 0 and no output, hand over
```

Selection: registry → `auto` probe (relay; if the child dies immediately or never draws, offer
handover; remember the answer for that tool) → unknown tools default to `relay` (the honest default:
`xterm-256color` is what they were written for). A pane's header always says which mode is in use and
the palette can switch it for the session.

#### 21.5.4 The host pane is the same pane

A hosted program is not a special region: it splits, resizes, zooms, focuses and themes like any
other pane (W3). What it does not get is our write safety: the `unmanaged` badge and §19.10's four
rules apply. Hosted programs never run in the background they do not start themselves: a pane that
has no reader loses its pty buffer at the kernel's pace, not at a growing cost, and panes are never
auto-opened for them beyond the trigger rules of §21.6.

### 21.6 Contextual micro-panes (C19, D34)

The observation behind this section is that the terminal's expensive moments are not the commands —
they are *finding out what the command is doing*. `lsof | grep` needs the port first; `iotop`
needs root; knowing whether the copy is finished needs a second terminal. The workspace already
knows the process, its sockets, the mount it writes to and the job it started. Micro-panes are that
knowledge made visible **at the moment it is true**, without asking.

A micro-pane is a small docked pane, spawned by a **rule**, showing one subject. Rules are data:

```toml
[[trigger]]
id       = "ports.new_listener"
when     = "proc.new && proc.has_listen_socket"      # codex-lang over the graph
show     = "ports.for_pid(proc.pid)"                 # a cell path or a call
title    = "ports · {proc.name} ({proc.pid})"
dock     = "bottom-right"
size     = "40% x 8"
ttl      = "on_subject_exit"     # on_subject_exit | 30s | manual (pinned)
focus    = "never"
priority = 60
cooldown = "30s"
suppress_when = "proc.name in ['codex', 'codexd']"    # never show for ourselves
```

**Built-in rules** (the ones that ship enabled; each names its source and its cost class):

| Rule | Trigger | Shows | Source (macOS / Linux) | Refresh |
|---|---|---|---|---|
| `ports.new_listener` | a process starts listening | its TCP/UDP sockets, addresses, ports | `lsof -nP -i -a -p PID` (both) or `/proc/PID/fd` → `/proc/net/tcp` | 1 s |
| `ports.conflict` | a `bind` failure in a spawned job | who holds the port | same | once |
| `proc.exit` | a job's process exits | status, duration, last lines of stderr | our job table | event |
| `mount.io` | a copy / rsync / delete is running | read/write throughput of the device and mount | `/proc/diskstats` (L), `iostat -d -w 1` (macOS/Linux), delta of mount free space | 2 s |
| `fs.busy` | a walk is scanning a big tree | entries/s, bytes, matches so far | our own counters | 4/s |
| `search.progress` | `rg`/`fd`/`recall` running | files scanned, matches, elapsed | child statistics or our parser | 4/s |
| `git.state` | a repo of the cwd becomes dirty or changes branch | branch, ahead/behind, staged/unstaged/untracked/conflict counts | `git status --porcelain=v2 --branch` | 5 s + on write |
| `diff.pending` | a write is staged at the gate (§24.2) | the colour diff of what will change | the plan | event |
| `proc.net` | a job's process opens connections | local↔remote, bytes | `lsof -i -a -p PID` | 2 s |
| `disk.fill` | a mount crosses 90% used | free space, largest recent writers | `statvfs`, our walk cache | 30 s |
| `index.lag` | indexing is behind | queue depth, ETA | indexer counters | 1 s |
| `watch.changed` | a watched config file changes on disk | which file, what changed (diff), by whom (if known) | watcher events (§9.3) | event |

**What it costs, measured (tui annex §B.1).** The listener table is polled, not evented — there is no
kernel event for `listen()`: on this machine `lsof -nP -iTCP -sTCP:LISTEN` took 40 ms, bare `lsof`
302 ms (1 Hz of it is 0.3 of a core), `nettop -L 1` 19 ms without root. Plan: poll the *table* every
2–5 s, diff on `(proto, addr, port, pid)`, resolve the owner lazily for the new rows. macOS has no
`/proc`; per-process disk IO is available unprivileged through `proc_pid_rusage` (~2 µs per pid, but
readable for only 542 of 842 processes — the rest are root or system), and `fs_usage` needs root;
`iostat -d -w 1` gives per-device throughput. On Linux `/proc/diskstats` and `/proc/PID/io` are the
sources (own processes only without capabilities), `ss -ltnp` the listener table. And on macOS 27.3
`/usr/bin/rsync` is **openrsync**, which has no `--info=progress2` — the rule detects the flavour
before trusting a progress line (tui annex §B.1).

**Lifecycle rules that keep it from nagging (W4):**

- One micro-pane per `(rule, subject)`; a repeat updates in place, never stacks.
- Never takes focus; never blocks input; the dock holds at most 3 (`max_docked`), the oldest
  un-pinned one yields.
- Default `ttl`: leave when the subject ends (process exits, search finishes). Pinning (`p`)
  converts it to a normal pane; dismissing (`d` or `×`) suppresses the rule for that subject for
  the session; `D` suppresses the rule entirely.
- Budget: total sampling across all rules ≤ 5% CPU and never on the UI thread — sampling is a
  provider call in the session worker, results arrive as an epoch delta; while the workspace is
  hidden or idle the samplers are paused (§21.10).
- Permission honesty: a source that needs root (`fs_usage`, `nettop` on other users' sockets) is
  replaced by the best unprivileged proxy, and the pane's header says `partial` rather than lying.
- A user formula in `when`/`show` may read any cell (`proc.*`, `ports.*`, `mount.*`, `job.*`,
  `git.*`) and call any `fn.*` — the same language, the same resolver as §8 (R56).
- Discoverable, not mysterious: the first time a rule fires for a user, the pane's header carries a
  `?` that opens the rule's text; and `codex tui --triggers` lists them.

### 21.7 The two bars (C20, C28, D35 revised)

Round 2 split the bars by rate of change; round 3 gave the split a direction and a left edge:

- **Bottom bar — where you are and what the machine is doing.** Left, immediately after the state
  glyph: the place cluster — `cwd`, then the file-tree counts, then the directory size, then git.
  Right: the machine cluster — process tree, queues, filesystem usage, package manager, kernel,
  session, clock.
- **Top bar — what this session is, and what the daemon is doing for it.** Left: session,
  project, shell, toolchain, host. **Centre: the daemon segment (§21.7.2).** Right: alerts only
  (index lag, daemon degraded, stale panes, pending confirmations).

The state glyph is the first cell of the bottom bar and the anchor of the layout: `●` idle, `⠋`
running, `⌛` evaluating, `⚠` attention (§21.13 has the glyph table).

| Segment | Bar · zone | Text (default) | Source | Class |
|---|---|---|---|---|
| `state` | bottom · left (first) | `● idle` · `⠋ running pueue` · `⌛ evaluating` | job table + prompt state | 100 ms |
| `fg` | top · left (first) | `◆ build · ch 3 · node 38% · 12s` — only while a job is watched (§21.11); absent otherwise | job table + the root's process tree | 1 s |
| `dir` | bottom · left | `~/codex-engine` | `ctx.cwd` | event |
| `tree` | bottom · left | `▸ 6 ds · 14 fs` | `fs.<cwd>` children: dirs, files, links (one level, cached) | 5 s / event |
| `dirsize` | bottom · left | `2.3 MB` | recursive size from the walk cache | 30 s / manual |
| `git` | bottom · left | `main ⇡2 ⇣1 !3 ?2` | `git.state` (§21.7.1) | 5 s / event |
| `procs` | bottom · right | `ps 3 ch · 34%` | the shell's process tree (`ps.*`, `@cpu` summed) | 1 s |
| `queue` | bottom · right | `▸▸▸▸▁ 2 ops` | job table, drawn as progress blocks | 100 ms |
| `fs` | bottom · right | `fs 62%` | `mount.<cwd>.used` | 30 s |
| `pkg` | bottom · right | `nix` · `brew+nix` | `pkg.default`; both when both are active | 30 s |
| `kernel` | bottom · right | `Darwin 27.3` | `sys.kernel` | boot |
| `session` | bottom · right | `sess 01jg7k · 12 steps` | `session.<id>` card (§22.4) | event |
| `clock` | bottom · right | `12:04` | time | 30 s |
| `project` | top · left | `codex-engine` | git root basename | event |
| `shell` | top · left | `fish 4.8` | `shell.default` | event |
| `toolchain` | top · left | `rust 1.83 · clang 19` | `dev.*.default` | 30 s |
| `host` | top · left | `mds@mac·ssh` | `ctx` | event |
| `alerts` | top · right | `idx 2 s` · `! grant` | status, index, gateway | 1 s |
| `daemon` | top · centre | `index 42% · 2 jobs` · `queued 2 · ~6s` · `●` | daemon scheduler for this client (§21.7.2) | 4 Hz active |

**Placement is data.** A segment declares `bar` (`top` | `bottom`), `zone` (`left` | `center` |
`right`) and `priority`; the layout above is only the default. `:bar hide fs`, `:bar show pkg`, `:bar move fs
top` and the palette move or toggle any segment for the session; `segments.toml` persists it.

**Widths.** ≥ 160 cols: all. 120–159: drop `dirsize`, the kernel detail and `host`. 80–119: bottom
is `state · dir · tree · git` | `queue · fs · clock`; top is `project · shell · toolchain`.
< 80: `state · dir` | `clock`. A segment that does not fit is omitted, never truncated into
something untrue; `dir` truncates from the left to its last two components.

**Numbers are capped, not rounded into lies**: `tree` counts cap at `99+`; sizes to three
significant figures; percentages to whole numbers; the queue is five block cells, not a percent.

**User segments** are the same shape as built-ins (R56):

```toml
[[segment]]
id       = "pueue.queue"
bar      = "bottom"        # top | bottom
zone     = "right"         # left | right
priority = 60              # higher survives longer when the bar is narrow
text     = "queue {pueue.queue.depth}"
refresh  = "5s"
when     = "pueue.queue.depth > 0"     # absent when false
style    = "accent"                    # a theme token, not a colour
```

#### 21.7.1 What keeps the bars cheap

- A segment is a **cell or a call** evaluated at most once per its refresh class — never per frame.
- The scheduler is per-class (`event`, `100 ms`, `1 s`, `5 s`, `30 s`, `60 s`) with jitter and a
  coalescing window so that the default set never aligns into one expensive tick.
- Each segment is counted in one of four cost classes (tui annex, 2.2): **µ** a graph read (< 0.05 ms),
  **s** a syscall (< 0.2 ms), **p** a spawn or `/proc` read (1–20 ms — `git status`, `lsof`), **X**
  > 50 ms (worker only). A `p`-class segment is cached: `git status` per repo at most once per 2 s
  with `--no-optional-locks` (a status that takes a lock stalls the user's own git), `pkg` scans are
  TTL'd in the graph (§17.5 `ttlMs`), and `dev.*` defaults come from the resolver, not from running
  `rustc --version`. This is the trick starship uses in its own way: it does *not* cache across
  prompts, it runs modules in parallel under a 30 ms scan timeout and a 500 ms command timeout
  (tui annex, 2.1) — we take the time-box and the parallel scan, and add the event-first cache because
  our bars are always on screen.
- **Idle:** after 15 s without input and no running job, ticks drop to 1 s and the bars redraw only
  when a displayed value actually changes (NFR17, §21.10).

#### 21.7.2 The daemon segment — top bar, centre (new in v0.9, from C54)

One segment, in the middle of the top bar, says what the daemon is doing **that concerns this
client**: the client's own work, the work it is queued behind, and a one-word summary when the
daemon is serving someone else. It is a view of the daemon's scheduler made for a status line, not
a log.

| Priority | State | Text (example) | Glyph | Motion |
|---|---|---|---|---|
| 1 | blocked on us | `awaiting confirm` · `auth needed` | `◇` | none, accent |
| 2 | our foreground job | `build ▸ ch 3 · 38% · 12s` | `◆` | progress, 4 Hz |
| 3 | our background job | `index 42% · 2 jobs` | `◐` | progress, 4 Hz |
| 4 | acquiring (ours) | `install mlr 2/3` · `fetch taplo 40%` | `↓` | progress, 4 Hz |
| 5 | queued behind others | `queued 2 · ~6s` · `queued (2 other) · ~6s` | `⧗` | glyph only |
| 6 | serving other clients | `busy · 3 jobs · 2 users` | `◦` | none, dim |
| 7 | idle | `●` (or nothing at ≥ 120 cols) | `●` | none |

Rules:

- **One line, one state, highest priority wins; the rest are counts.** `index 42% · 2 jobs` is
  enough; the full queue is a click away (`daemon` view; `d` from the prompt).
- **The daemon speaks for the asking client.** "3 jobs" without an owner is never shown for jobs
  that are not ours; other users' load appears only as `busy · n jobs` when it delays us, and the
  wait estimate is `queued 2 · ~6s`.
- **Colour roles**: accent while working for us, muted for other-client load and idle, warning for
  "awaiting confirm". Glyphs follow the tier ladder (§21.13.2); a braille spinner turns only while
  something of ours is actually progressing.
- **Rates**: percent at 4 Hz, spinner at 10 Hz (a braille cell cycling at most ten times a second —
  the research puts spinner cadence at 5–20 Hz and Card's response-time table requires ≥ 10 Hz for
  a perceived animation), wait estimate at 1 Hz; state changes are events. Nothing redraws when
  idle.
- **Width**: at < 100 cols the segment collapses to the glyph and a percentage; at < 70 it is
  dropped and the bottom-bar state glyph carries the busyness.
- **Click / `g` prefix**: the daemon view opens; the segment is an entry point to occupancy,
  workers, queue, jobs, rates and recent activity.

### 21.8 Themes and colour (C22, C40, D38, D58)

A theme is a TOML file of **semantic tokens**; built-ins are ports of community palettes with
attribution, so nothing is invented. The default set is curated in §21.18.3 — six families, nine
variants, plus `terminal` derived from the terminal's own palette — and a theme may also define the
depth tokens of §21.16 (scrim alphas, `depth.edge`, surface gradients):

```toml
# ~/.config/codex/themes/mine.toml
extends = "catppuccin-mocha"          # optional; a built-in or another file

[ui]
bg         = "#1e1e2e"
panel      = "#181825"
border     = "#313244"
border_focus = "accent"
text       = "#cdd6f4"
muted      = "#6c7086"
accent     = "#89b4fa"
ok = "#a6e3a1"; warn = "#f9e2af"; err = "#f38ba8"; info = "#89dceb"
selection  = "#313244"
cursor     = "#f5e0dc"

[ui.diff]
add = "#a6e3a1"; del = "#f38ba8"; mod = "#f9e2af"

[ui.syntax]                          # optional; tree-sitter scope → token
keyword = "mauve"; string = "green"; number = "peach"; comment = "muted"

[ui.glyphs]
focus = "●"; ok = "✔"; warn = "⚠"; err = "✖"; stale = "◌"    # ASCII fallback: "*", "v", "!", "x", "o"
```

- **Ship:** `codex-dark`, `codex-light` (neutral), `catppuccin-mocha`, `catppuccin-latte`,
  `tokyonight-night`, `rose-pine`, `gruvbox-dark`, `nord`, `solarized-dark` — each a small file and a
  line of attribution (licence of the palette is the palette's own; the token names are ours).
- **Detect:** depth from `COLORTERM` = `truecolor`/`24bit` (case-sensitive), else 256 when `TERM`
  contains `256color`, else 16 (tui annex §3); light-or-dark from the terminal's background reply
  (OSC 11) with a timeout, else a config key, else dark; `NO_COLOR` (present and non-empty) → the
  monochrome theme, where meaning survives by glyph and weight (W6, NFR21).
- **Degrade:** truecolor → 256 (nearest in the xterm cube) → 16 (role → ANSI 0–15). The role mapping
  for 16 colours is part of the theme, not computed, because ANSI slots are the user's terminal
  palette and cannot be assumed.
- **Apply:** `:theme <name>` in the prompt or the palette, live, with preview; the choice persists in
  config; the same tokens feed bars, panes, hosted-program chrome, diffs, tables and charts.
- **Contrast:** the theme linter checks every role against `bg` and `panel` at WCAG AA — 4.5:1 for
  body text, 3:1 for large text and UI borders (`codex theme check`, tui annex §3) — and the tests assert
  meaning is never carried by colour alone.

### 21.9 The find modal: one query, four sections, narrowing, editing (C21, C27, D36–D37)

`Ctrl+F` opens the centred modal over the grid. One input line, one query. **Four** sections
beneath it, always in this order: **executables**, **configs**, **paths & files**, **sessions**.
The order is the workflow: the thing you type is usually a binary, the thing you then want is its
config, the evidence is a file, and the precedent — if you have done this before — is a session.

```
┌ find ─────────────────────────────────────────────────────────────────────────┐
│ ❯ ripg                                                     12 matches · Tab ▸ │
├────────────────────────────────────────────┬──────────────────────────────────┤
│ ▾ executables                              │ rg   /opt/homebrew/bin/rg        │
│   ● /opt/homebrew/bin/rg      finish       │ ripgrep 14.1.1 · MIT/Apache      │
│ ▾ configs                                  │ ripgrep configuration files      │
│   ◆ comp.ripgrep → ripgrep.toml toml       │ ~/.ripgreprc          (json)     │
│ ▸ paths & files               (4)          │ Enter dot · e edit · p pin       │
│ ▸ sessions                    (2)          │                                  │
├────────────────────────────────────────────┴──────────────────────────────────┤
│ Tab section · ↑↓ move · Enter dot · e edit · p preview · Esc close            │
└───────────────────────────────────────────────────────────────────────────────┘
```

**Sections are populated by the same query**: `bins` (executables on `$PATH`, plus a switch table for
a command already dotted), `configs` (every `comp.*` and every config cell whose name,
description or facet matches — including configs for binaries you have *not* dotted: the row
`comp.ripgrep → ripgrep.toml` is reachable from typing `ripg` alone), `paths & files` (matches in
the path dictionary, then a bounded `fs` walk of the cwd), and `sessions` (§22) — matches in the
cards: id, tags, topics, summary, entity names, cwd, dates ("`fish` + `path`" finds the session
whose card says so, and a session is opened, not dotted).

**Namespaces complete as you type.** The prompt and the modal both complete a namespace prefix to
its dotted form and then complete the segment after it against the graph: `bi` → `bin.` (then the
executables), `pa` → `path.` (the `fs` path form; `path.` is an accepted alias of `fs.`), `confi`
→ `config.`, `ses` → `session.`, `comp` → `comp.`, `env`, `pkg`, `ps`, `ctx`. When a namespace is
active the modal filters its sections to it, states the namespace in the query line (`in bin.`)
and shows every row as a completion against that context — the list you see is exactly the set the
prefix would complete to. Typing `session.` puts the cursor in the sessions section.

**Narrowing is the dot.** `Enter` on a row does not execute — it *dots*: the prompt becomes
`bin.rg` (or `comp.ripgrep`), the sections re-query under that prefix, and the modal stays open on
the narrower set (facets first, then config values, then switches). `Esc` pops one dot level; `Esc`
at the start closes the modal. This is the same grammar as everything else (§7.2): the modal is not a
second system, it is the resolver with a palette.

**Ranking** is nucleo (the engine Helix uses; already in the dependency set for recall, V23):
smart-case, separator bonuses, path-aware; ties broken by section order then by `@recent`. Latency
target: first results in ≤ 30 ms p95 over 300k entries (NFR20), results stream per section.

**Preview** (right side): bins → path, resolved version, provider role, first lines of `--help`,
which facets exist; configs → the value with type and source span, the doc comment above it, and a
`@layers` summary; files → bat-style preview with the syntax highlighter; switches → the typed
argument list with derived types (§8.6).

**Inline editing** (R51, D37): from a config row or a value in the preview, `e` opens the editor
*in place*. What editor is shown is decided by the schema, not by the user:

| Kind | Editor | Keys |
|---|---|---|
| bool / toggle | switch, shows both words | `Space`, `y`/`n` |
| enum / union | option list with the schema's description for each | `↑↓`, `Enter` |
| number with unit | numeric field with stepper, unit suffix | `↑↓`, digits |
| string | single line, completion from pool if one exists | `Tab` completes |
| list | one row per item, add/remove | `a`, `d` |
| map / object | drill into the key list — the same modal, one level down | `Enter` |
| path | path completion from the graph | `Tab` |
| secret (`@secret`) | masked, edit requires `--reveal` semantics and a confirm | `Ctrl+R` reveal |

The doc line under the field is the value's `@doc` — the comment above the key in the file, or the
schema's description; this is where "the documentation above the value dictates so" (C21) becomes a
type: an enum's options *are* the documentation. The edit is **staged**: the row is marked, the
footer shows `1 change pending`, and `Ctrl+S` opens the plan (§24.3) as a unified diff with
`Apply? y/n`; `Esc` cancels the field, `Esc` twice discards all staged edits, `E` opens `$EDITOR`
at the value's line for anything the inline editor cannot express, and `u` after commit is undo
(§24.6). The agent uses the *same* call (`resolve` → `set` with the typed argument); there is no
modal-only path (R51).

**Ghost completion in the prompt** is a different, smaller mechanism: as you type at the prompt, the
resolver offers one completion — from the path dictionary, from history (`@recent`), from a command's
switch schema when the last token is a flag — drawn in the `muted` token, accepted word-by-word with
`Alt+→` / `Ctrl+→` and wholly with `Tab` at the prompt. It is never a suggestion you have to dismiss:
`Esc`ing on the line erases the ghost, and it is computed from the resolver, not from a model.

### 21.10 Physics: fluency, animation, idle (C22, R54, NFR17)

Fluency is a scheduling contract, not a feeling. Named classes, one scheduler:

| Class | When | How |
|---|---|---|
| **input** | a key arrives | handled on the next loop turn; the frame is drawn within 16 ms p95 (NFR17) |
| **stream** | a pty or job produces output | read into a bounded ring; parsed and rendered at most once per frame; frames only while something changed |
| **watch** | an inotify/kqueue event | coalesced over 50 ms, then one refresh of the affected panes |
| **tick** | a segment or a sampler is due | per its class (§21.7.1), jittered, coalesced |
| **slow** | 30 s and 60 s polls | never on the UI thread; results arrive as epoch deltas |

- **A frame is drawn only when something changed.** No empty animation loop: the TUI blocks on
  input/pty/timer with a computed deadline, and the deadline is "never" when nothing is due. Idle
  means a tick per second or slower and no redraw at all (NFR17).
- **Animation is for state changes, never decoration**: an overlay fades/slides ≤ 120 ms, a micro-pane
  docks in 80 ms, a progress bar advances only on measured progress, a spinner exists only while a job
  is running. Nothing loops while the machine is quiet. `motion = "full" | "reduced" | "none"` in
  config; automation in tests runs with `none`.
- **Work never blocks the frame.** Parsing a big file, walking a tree, hashing, sampling: all off
  the UI thread, returning via a channel; a pane shows `◌ working` not a frozen border.
- **A limit on layout storms.** A resize drag debounces at 30 ms; a pane's reflow is computed once
  per size; nested splits do not recompute children until drawn.
- **Idle does not mean blind**: watchers keep running (a file that changes appears), the state
  segment stays true, and the workspace wakes on the next event — it just does not paint to say so.

### 21.11 Operations carry progress (C22, R53, D39)

Every long thing the workspace can start is a **job** — the same `jobs.*` domain the language and the
agent see (§7.6): `{id, op, subject, phase, progress, cancellable}`. Presentation is one model, four
views: a row in the bottom bar (`⠋ 2 jobs`), a **jobs sheet** on `Ctrl+Shift+J`, a micro-pane for the
subject (§21.6), and a **toast** when one finishes.

The sheet is the Finder's copy dialog, in text: a centred list — each row a job, its subject, a
determinate bar when totals are known else a measured counter (`files/s`, `bytes/s`), an ETA only
when it is calm enough to be honest (at least 10 samples and a stable rate), `x` to cancel, `h` to
hide. `Esc` hides it; it comes back if a job errors. Completion toasts are one line, take no focus,
and carry the undo key for anything that wrote.

- **Totals come from the graph**: a copy/delete knows the source's size and item count (stat and a
  cached walk); a search knows nothing, so it shows counts, not a percentage; an install delegates to
  the manager's own progress lines (§7.7) and shows those parsed.
- **Cancel is real**: SIGTERM → 2 s → SIGKILL, partial results recorded, the sheet says `cancelled`.
- **Estimating is optional**: an operation may be `indeterminate` from start to finish; the sheet then
  shows elapsed and rate. No fake progress bars.
- **The agent sees the same jobs**: a job's progress is a cell (`jobs.<id>.progress`), so an agent can
  ask `jobs.(wait)` rather than poll.
- **A job's output opens as a floating pane** (C34–C36): `Enter` on the sheet's row, a job that asks
  for attention, or `--watch` at dispatch, floats a pane over the grid (§21.16). Its frame is
  `border.focus`; the **top-left border region** carries the job's attribute strip, bounded to the
  pane's width —
  `◆ build · pid 4821 · ch 3 · 42% · 12s · ▉▉▉▌░`. Fields drop from the right when narrow (first the
  elapsed time, then cpu, then children, then pid); the job's name never drops. The strip is part of
  the border, not a second header row: it sits in the frame's top-left corner, like a title with
  data. The pane is movable (`Alt+←→↑↓`), resizable from its bottom-right corner, closed with `q` —
  closing stops *watching*, not the job.
- **Foreground jobs tone the workspace down** (C34): when the floating pane is focused and the user
  is waiting on it — the job is in `foreground` — everything below it in the workspace is dimmed by
  the §21.16.2 recipe; the two bars are **not** dimmed. A job running in the background while you
  work elsewhere does not dim anything; it lives in its bar row and its micro-pane.
- **The top-left indicator** (C35): while a job is watched or waited on, the top bar's first
  cluster becomes the job's **rolling summary** — the root process and a concise account of its
  children: `◆ build · ch 3 · node 38% · 12s`. The root is the job's name and pid; `ch N` is the
  live child count; the named child is the busiest one right now, and it changes as children come
  and go (that is the *rolling* part — one line, refreshed at the 1 s class, never a list). When no
  job is watched, the first cluster is the session segment (§21.7).

### 21.12 Discoverability, help, first run (C22)

- **The bottom bar is a keyboard hint line while an overlay is open**: `Tab section · ↑↓ move · Enter
  dot · e edit` for the find modal; the normal bar returns when it closes. The hint is generated
  from the same key map the keyboard handler reads — it cannot go stale.
- **`?` at the prompt** opens a searchable help overlay: this screen's keys, with the meaning, and
  the same list the palette shows. `?` inside a host pane is passed to the program (W2 rules).
- **The palette** (`Ctrl+Shift+P`) lists every action with its name and its current binding: focus
  left, split down, hand over pane, pin micro-pane, theme: nord, jobs, triggers, index. It is the
  discoverability of last resort and the reason no hidden feature ever needs a manual.
- **Empty states are written**: a pane with nothing to show says what it is and what to type
  (`no match in configs — Ctrl+F ser`), never a blank region.
- **First run** is one screen, not a tour: "Tab moves, Ctrl+F searches, Ctrl+\\ sends a key through.
  ? shows everything." — dismiss once, never again.
- **`codex tui --print-keys`** emits the active key map (a test artifact and a debugging aid).

---

### 21.13 Glyphs, borders, and the visual language (C30, C31, C37, C38, C41; D48 revised, D55)

Round 3 asked for honest glyphs; round 4 corrected the reading — the **glyphs are the point**,
ASCII is the floor, and the taste is fine detail: rounded corners, braille spinners, hairline ramps,
nothing heavy where something finer will do.

**1 · Three tiers, one meaning table.** Every semantic glyph has three forms and the table below is
the single source: `nerd` (a curated Nerd Font icon, §21.18), `unicode` (box, block and braille
characters — the default), `ascii` (the last resort, for a terminal that has nothing else). The
`glyph_profile` setting picks the tier; the default is `unicode`; `nerd` is used when the user has
confirmed it on `:glyphs test` or the terminal declares one of the curated fonts (§21.18.2). A tier
never renders a missing-glyph box: an absent glyph degrades to the next tier's. Nerd codepoints are
**generated at build time** from the Nerd Fonts glyph-name table, not typed by hand into the source.

**2 · Elegant by default.** Rounded corners `╭ ╮ ╰ ╯`; braille spinners `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏`;
hairline separators; fine ramps — `▏▎▍▌▋▊▉█` (left eighths) for a progress fill with `░` as the
track, `▁▂▃▄▅▆▇█` only inside the `blocks` profile, and **braille** for sparklines everywhere
(§21.14) rather than stacked blocks. Fine means more steps and fewer heavy cells: `▉▉▉▌░░░░`
rather than `███───`, `┄` for a provisional rule, `┄┄` for a drop target.

**3 · Flat and quiet, with depth only where §21.16 puts it.** Frames are one cell; surfaces are
flat; colour comes from tokens and never carries meaning alone (NFR21); the only depth effects are
the ones §21.16 defines (backdrop tone, surface gradients, frame weight).

**4 · The Plan 9 hint** (screenshot in `docs/1-specification/03-inspiration/plan9-rio-desktop.jpg`, notes
in `docs/1-specification/03-inspiration/README.md`): rio itself draws a thin uniform frame and a scrollbar and
nothing else — "no title bar, no icons"; the filled strip that reads as a title bar in the photo
is acme's tag line, and the small strip of stacked traces is `stats(8)`, a rolling graph updated
once a second. What we take: frame = border token, a filled tag row carrying the pane's name,
focus = a heavier frame and a darker accent token, flat surfaces, overlays rather than re-layout
(modals float, the grid stays), and metric widgets that look like `stats` strips. What we drop:
the fixed palette, per-window scrollbars, the mouse-first feel, rio's lack of any title at all.
(`../02-research/visual-language.md` §K.)

#### 21.13.1 Border families and tokens

A *family* is a character set; a *token* names where a family is used. The default family is
`rounded`; the others are selectable per token in a theme.

| Family | Corners | Edges | Belongs |
|---|---|---|---|
| `rounded` (default) | `╭ ╮ ╰ ╯` | `─ │` | widgets, popups, the find modal's input |
| `round-heavy` | `╭ ╮ ╰ ╯` with `━ ┃` | heavy | the focused pane's frame |
| `double` | `╔ ╗ ╚ ╝` | `═ ║` | modals, confirmations |
| `plain` | `┌ ┐ └ ┘` | `─ │` | when a theme asks for sharp |
| `heavy` | `┏ ┓ ┗ ┛` | `━ ┃` | focus in the `plain` theme |
| `block` | `▗ ▖ ▝ ▘` | `▄ ▐ ▌ ▀` | notifications, the job badge |
| `dashed` | `┌ ┐ └ ┘` with `╌` edges | `╌` | previews and drop targets — never a primary frame |
| `ascii` | `+ + + +` | `- \|` | the `ascii` profile, which maps every family to it |

| Token | Default family | Where |
|---|---|---|
| `border.widget` | `rounded` | every pane frame |
| `border.focus` | `round-heavy` | the focused pane's frame |
| `border.modal` | `double` | find modal, sheets, confirms |
| `border.popup` | `rounded` | menus, value editor, help |
| `border.notify` | `rounded` | toasts, micro-panes |
| `border.rule` | `─` | separators inside a pane |
| `border.dashed` | `dashed` | drop target, provisional split preview |

`BorderType` in ratatui has `Plain`, `Rounded`, `Double`, `Thick`, the multi-dash lines and four
quadrant sets — **no single-dash dashed border**; single-dash `┄` (U+2504) exists in Unicode, so the
`dashed` family is drawn by our own frame code where the library's set does not reach. Focus is
carried by three channels together: the family change (`rounded` → `round-heavy`), the `●` marker in
the title row and a reverse-video title; the accent token is a fourth, never the only one
(`../02-research/visual-language.md` §2, §4).

#### 21.13.2 Glyph table

Coverage was measured across 13 fonts (Menlo, Monaco, Courier New, Symbols Nerd Font Mono and nine
NFM faces): braille (U+2800–28FF) exists in all the open fonts and in **none** of Menlo, Monaco and
Courier New; `✓` is in 6/13, `✕` 4/13, `▸▾` 5/13, `⚠` 3/13 — so the table below uses the glyphs
that are actually present, and every tier has a column (`../02-research/themes-and-glyphs.md` §3).

| Meaning | `unicode` (default) | `blocks` | `ascii` |
|---|---|---|---|
| collapsed / expanded | `›` `v` | `›` `v` | `>` `v` |
| directory / file | `●` `○` | `●` `○` | `d` `f` |
| symlink | `→` | `→` | `->` |
| clean · modified · untracked | `✓` `●` `?` | `✓` `●` `?` | `+` `!` `?` |
| ahead · behind · stash | `↑` `↓` `*` | `↑` `↓` `*` | `+` `-` `*` |
| idle · running · evaluating | `·` `●` `⠿` | `·` `●` `◌` | `.` `>` `@` |
| spinner (while running) | `⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏` | `▘▀▝▐▗▄▖▌` | `\| / - \` |
| ok · warn · error | `✓` `!` `✕` | `✓` `!` `✕` | `+` `!` `x` |
| stale · partial · unmanaged | `◌` `…` `◇` | `◌` `…` `◇` | `o` `.` `o` |
| pinned | `◆` | `◆` | `!` |
| scroll indicators | `▲` `▼` `▐` | `▲` `▼` `▐` | `^` `v` `#` |
| sparkline cell | braille `⣀⣤⣶⣿` | `▁▃▅▇` | `_.-=+*#@` |
| progress fill + track | `▏▎▍▌▋▊▉█` + `░` | same | `#` + `.` |
| tree branch | `├─` `└─` `│` | same | `\|-` `` `- `` `\|` |
| session / step | `≡` `#12` | same | `=` `#12` |
| job root | `◆` | `◆` | `*` |
| prompt chevron | `❯` | `❯` | `>` |
| provisional / drop | `┄` `╌` | `┄` `╌` | `~` |
| separators | `·` `—` `…` | same | `- ...` |
| key hints (Mac) | `⌘ ⌥ ⌫ ⏎` | same | `Cmd Opt BS Ret` |

The `blocks` tier is the fallback when braille is absent — the usual case on macOS, where the
default terminal font is Menlo (no braille) — and the spinner and sparkline columns are the only
ones that change. The spinner is the only animation and only while a job runs (§21.10).

**Bans, from the emoji and width data:** no emoji-presentation characters — the 33 BMP ranges
(e.g. U+231A–231B, U+23F0, U+25FD–25FE, U+2614–2615, U+26A1, U+26AA–26AB, U+2705, U+274C, U+2B1B–2B1C,
U+2B55) and the supplementary pictographs U+1F300–1FAFF including the clock faces U+1F550–1F567.
That removes `⌛` (the old "evaluating" glyph), `⏳`, `⏰`, `⌚`, and every 🕐. `⚙`, `⚠`, `⚑`, `▪▫`,
`↔↕`, `↩` are *text by default* and turn into two-cell colour emoji where the font lacks them —
avoided for the same reason. No `①②`, no `ⅠⅡⅢ` (0–1/13 coverage); no ZWJ sequences, no VS16, no
keycaps, no flags, no skin-tone modifiers — every glyph is **one** codepoint. Almost everything here
is East-Asian **ambiguous width**; assume narrow, never enable the "ambiguous = double" setting, and
let `:glyphs test` confirm widths with its CPR probe. Powerline separators stay excluded (Private Use
Area, patched fonts).

#### 21.13.3 Glyphs everywhere: the grammar

C43 asks for the Unicode sets used as far as they carry meaning — not decoration. The rule: **a
datum that has a kind or a state gets a glyph from §21.13.2, in data as well as in chrome**, and
the glyph degrades with the tier. Where they go:

| Where | Glyphs | Example |
|---|---|---|
| timestamps | none — a leading `·`, an em-dash for a range | `· 12:04:31 — 1.42s` |
| prompt echo (§21.15) | `·`, `#`, `✓`/`✕` | `· 12:04:31  ~/codex-engine  #12  0.42s  ✓ exit 0` |
| log lines | a level glyph column, aligned | `✕ error  E_PATH  …` · `! warn` · `● info` · `· debug` · `○ trace` |
| job lines | `◆` root, `├─`/`└─` children, spinner, fill | `◆ build · ch 3 · node 38% · 12s · ▉▉▉▌░` |
| process panes | family tree, cpu ramp, state | `◆ 4821  node  38%  ▉▉▍░░` |
| session steps (§22.2) | `+` add · `~` amend · `✕` unset · `✓` commit · `◇` refused · `≡` step | `#12 ~ plan  comp.fish` |
| git | `↑` `↓` `●` `?` `✓` | `main ↑2 ↓1 ●3 ?2 ✓` |
| search results | section marks, match count | `▾ executables (3)` |
| tables | `✓`/`✕`/`—` in cells | `✓ enabled` |
| file trees | `├─ └─ │` + collapsed `›` | `▾ src ├─ main.rs` |
| notifications | `✓` done · `!` warn · `✕` failed · `⠋` running | `✓ copied 42 files` |
| titles / headers | `◆` for the active surface, nothing for the rest | `◆ planes ─ …` |

Three rules keep it professional: **one glyph per meaning, everywhere** (the table is the only
source); **one column wide, always followed by a space** when it precedes text; and **no glyph is
required to read the line** — it repeats what the word or the position already says, so `NO_COLOR`
and the `ascii` tier lose nothing.

### 21.14 Metric widgets: histograms that attach (C32, D49)

The bars say *what* the state is; a metric widget says *how it got there*. When the user attaches a
metric — from the palette (`metric cpu`), the prompt (`sys.cpu.widget`), or by clicking a bar
segment — a small **docked pane** appears on the edge of the workspace, stays visible until closed,
and draws the metric's history. "Dropped but evident" (C32): it docks in 80 ms, takes no focus,
and its header is the only thing it needs to say what it is.

```
┌ cpu ──────────────┐   ┌ mem ──────────┐   ┌ disk io ───────────┐
│ ▁▂▁▃▂▅▃▂▁▂▃▅▂▁▁▂▃ │   │ 62% · 9.8/16G │   │ r ▁▂▁▁▂▅▃▂▁▁▂▁     │
│ 34% · peak 71%    │   │ ▃▅▂▁▂▃▆▂▁▂▃    │   │ w ▁▁▂▁▃▂▁▁▂▁▁▁     │
└───────────────────┘   └───────────────┘   └────────────────────┘
```

- **Scope.** A widget can be system-wide or scoped: `metric cpu`, `metric cpu --core 3`,
  `metric procs --pid 51233` (a process and its descendants), `metric disk --mount /`,
  `metric net --if en0`, `metric gpu`. Scoped widgets are what the micro-pane rules (§21.6) show
  when they ask for "the IO of that process".
- **Three views, one key.** `hist` (default) is a **braille** sparkline-area: two samples per cell
  horizontally and four levels vertically (`⣀⣤⣶⣿`), auto-scaled to the series' ceiling (CPU 100%,
  others to the observed peak or the last minute's max) — fine-grained, not a one-block-per-sample
  bar chart (C41); in the `blocks` profile it falls back to `▁▂▃▄▅▆▇█`, one sample per column.
  `gauge` shows the current value, its peak and a hairline fill bar (`▉▉▉▌░`); `list` is the
  activity-monitor view (one row per core, per process, per device, per interface). `Space` cycles;
  `↑↓` selects a series in `list`; `x` closes (and stops sampling); `p` pins it into the layout
  file; the widget's header is a normal pane header (`cpu`, `▸ 34%`).
- **Series and sources.** `sys.cpu` (total + per core), `sys.mem` (used, available, compressed,
  swap), `sys.disk` (bytes/s read+write per device), `sys.net` (rx/tx per interface), `sys.gpu`
  (utilisation, where the platform exposes it — otherwise the widget says `unavailable`),
  `sys.load`, `sys.battery`, `sys.power`, `sys.temp`. Each is a cell with a `@hist` ring
  (§21.14.1) so a widget and the language see the same numbers. Sources and costs are measured in
  `../02-research/metric-widgets.md` §C: the whole 1 Hz set costs about **250 µs/s on macOS**
  (`host_processor_info` 9.6 µs, `host_statistics64` 1.3 µs, `getifaddrs` 38.5 µs,
  `IOBlockStorageDriver` 96 µs for 10 drivers) and **23 µs/s on Linux** (`/proc/stat` 5.9 µs).
  Per-process figures come from `proc_pid_rusage` (~1.2 µs/pid). `sysinfo` 0.40 (MIT) already
  wraps the right macOS calls (per-core processor info, `NET_RT_IFLIST2`, `IOAccelerator`
  "Device Utilization %"); the gaps it leaves — memory *pressure*, per-process disk IO, GPU memory —
  are read directly. Two things are excluded by cost and entitlement, not by taste: `powermetrics`
  needs root, and sensor temperature through IOHID costs **~49 ms per scan** using private
  symbols, so `sys.temp` is class D: off by default, refreshed at most once a minute, and absent
  wherever it needs an entitlement. `stats(8)` on Plan 9 is the ancestor of this widget: one
  rolling graph per series, updated once a second.
- **Sampling.** One sample per second by default (config 0.5–4 s), driven by the scheduler class
  `1 s`; no widget open and no bar segment using the series → **no sampling at all** (NFR27).
  Samples are deltas for counters, so the first two samples are needed for a rate; the widget
  starts after its second sample and says `sampling…` for the first second rather than showing a
  fake zero.
- **History.** The ring holds 120 samples (2 min at 1 Hz) of one `u8` percent (or a small fixed
  record for byte counters) and one ring-level start time — timestamps are implicit, `t0 + i·dt`.
  With `u8` percent per core that is 960 B for 8 cores × 120 and 19 KB for 64 cores × 300; five
  widgets stay under 32 KB. Rings are **not** persisted and **not** written to the session journal
  (§22.8); closing a widget drops the ring.
- **It is a micro-pane.** A metric widget is the `metric.*` family of §21.6 with `ttl = manual`:
  docked, not focus-stealing, closed with `x` (which also stops its sampler), pinned with `p`.
  That reuses the micro-pane rules rather than inventing a second widget mechanism.
- **Layout.** Widgets live in a dock column on the right edge (or left, per theme) of the grid,
  each 18–24 columns wide and stacked; they participate in the layout store like panes, never
  in Tab order unless focused by click; a narrow terminal (≤ 100 cols) turns them into a
  full-width strip above the bottom bar. More than four widgets open → the dock scrolls with
  `Alt+↑↓`.

#### 21.14.1 The history ring is the contract

`sys.cpu@hist` is a value: a bounded array of the last N samples with timestamps, exposed to
`codex-lang` (`sys.cpu@hist.mean(60)`, `sys.cpu@hist.max`), to the agent (same call), and to the
widget. One source, three readers: the bar's `procs` segment, the widget's histogram, and a query.
The ring is written by a sampler owned by the session worker, batched per tick; a `@hist` read is
µ-class (no syscall).

### 21.15 The submission echo (C29, D50)

Because the bars carry the ambient facts, the transcript does not need to repeat them — but a
submitted line should be distinguishable from its result. After `Enter` the prompt line stays in
the scrollback as an **echo block**:

```
12:04:31  ~/codex-engine  #12                                   0.42s  exit 0
  total 142
  -rw-r--r--  1 mds  staff  4.1K  config.py
  …
```

- **Compact form** (default): `time · cwd · #step` on a dim rule line, duration and exit at the
  right; output indented **two spaces**. **Full form** adds the pid, the shell, the git branch and
  the step's id; **off** shows the raw prompt. `echo = "compact" | "full" | "off"` in config.
- The right-hand metadata is omitted when it is zero-valued (no `0.42s` on an instant query; no
  `exit 0` if the echo is configured compact and the exit was 0; an `exit 1` always shows).
- `#12` is the session step's `seq`, so the transcript is addressable: `session.<id>.step.12`
  resolves to the same record, and the echo line is clickable in the TUI (focus the step in the
  session pane).
- Output longer than the pane collapses the middle: `… 42 lines (z to expand)`.
- Hosted programs (§21.5) do not get an echo — their own screen is their output; the pane header
  shows the command that was run.

---

### 21.16 Depth: front, back, and how the workspace shows it (C33, C34, D51–D53)

Round 3 said "no shadows"; round 4 corrected what was meant: not a cast shadow, but a **depth that
reads** — the fronted thing evident, what is behind it visibly behind. A terminal has no alpha and
no compositor, so depth here is **tonal**: a scrim over what is behind, a subtle gradient on the
surface in front, and a heavier frame. That is what Textual does (`ModalScreen` with a
`$background 60%` scrim), what Neovim does with `winblend`, and what Material calls elevation drawn
in tones instead of shadows (`../02-research/depth-and-mouse.md` §2, §B).

#### 21.16.1 Layers

Every drawable surface belongs to exactly one layer. Top first:

| Layer | What lives there | Scrim |
|---|---|---|
| `bars` | the two bars (§21.7) | **never** — always at full strength (C34) |
| `notify` | toasts and notices | never; click-through |
| `modal` | find modal, confirms, value editor, sheets | over everything below, α 0.55 |
| `popup` | menus, completion, inline help | over everything below, α 0.35 |
| `dock` | metric widgets, floating job panes (§21.11), a floating session pane | over the grid, α 0.35 |
| `grid` | the pane tree, the prompt, the echo | — |

Within `dock` and `popup`, "front" is z-order: a click moves the region to the top of its own layer
(C36) — tmux's "front" behaviour. A `modal` is singular and holds one. The bars are not a layer
anything can cover.

#### 21.16.2 The scrim

When a layer is open, everything below it is re-rendered with foreground **and** background blended
toward the theme's base background by the layer's α: `c' = round(c + (bg − c)·α)`, glyph unchanged.
The glyphs stay readable as *context*; the colours stop competing for attention. In the default
theme, body text at α 0.55 drops from about 11:1 contrast to about 3.4:1 — legible grey, no longer a
focus cue (and focus never rests on colour alone anyway, §21.13.1).

- The bars are excluded **by rule**: C34 asked for them to stay "primarily evident", and they are
  the only thing on screen that names the session.
- In 16-colour mode or under `NO_COLOR` there is no arithmetic on the user's palette slots: a
  theme-declared **dim set** (`text` → `muted`, `border` → `bg`) plus reverse video on the modal's
  frame does the same job.
- **SGR 2 is never used for a scrim.** It dims foreground only, so a selection or a diff fill
  stays loud; it darkens toward black rather than toward the theme's background; and `SGR 22`
  clears bold along with it. It is kept for inline secondary text only (ghost completion) and
  never combined with bold.
- **Shadow** is an optional token, `depth.edge`, off unless a theme turns it on: one blank cell on
  the `modal`'s or `popup`'s right column and bottom row, background `blend(scrim_bg, #000, 0.22)`
  (`#1e1e2e` → `#171724`), corner omitted — a band, not `░▓` dithering, and no shadow at rest.
- The scrim is applied by the **compositor**, not by widgets: each region carries its layer; the
  frame pass blends the style of every cell under an open scrim. One linear pass over the cell
  grid, inside the existing budget (NFR30).

#### 21.16.3 Foreground jobs

When a job holds the prompt and the wait outlasts 100 ms (so a quick command does not flash), the
grid takes the same scrim at `depth.job_alpha` — default **0.35**; a theme may set it to the modal
recipe, 0.55. **Never dimmed**: the bars, the prompt/echo pane, the job's own floating pane or
sheet, hosted programs. It is **not modal**: `Ctrl+C` still reaches the job, `Ctrl+Shift+J` still
opens the sheet, a click on a dimmed pane is swallowed, the wheel passes. A background job — one
dispatched and walked away from — dims nothing.

#### 21.16.4 Surfaces and gradients

Depth is also texture: a surface may carry a **gradient**, a token pair and a direction, nothing
more.

```toml
[theme.ui]
bar          = { from = "surface.raised", to = "surface.bar", dir = "h", max = 40 }
modal.header = { from = "surface.panel",  to = "bg",          dir = "h", max = 40 }
focus.ring   = { from = "accent",        to = "accent.85",   dir = "h", max = 30 }
```

- **Chrome rows only**: the top bar, a modal's header row, the focused pane's title tab. Never a
  content area and never text foregrounds (Q38) — a gradient behind content fights the content.
- **Subtle, or flat.** The threshold comes from the colour arithmetic: a ramp earns its keep at
  ΔE ≥ 8 over at most 40 cells; closer than that the steps are invisible and it is a banded flat
  colour, so a stop pair with ΔE < 8 is rendered flat, by rule. No dithering: over ≤ 40 cells a
  24-bit ramp has about one step per cell — banding is a property of length, not of bit depth.
- **Degradation**: 16 colours or `NO_COLOR` → no gradient is computed (the surface is its `from`
  token); 256 colours → quantised to the nearest palette index; `motion = none` → static anyway.
- **Cost**: a 200×60 truecolor repaint is ~240 KB of escapes and sits inside the frame budget; the
  ramp is computed on resize or theme change, not per frame.

#### 21.16.5 Views and the tab strip (C33, D53)

The program's main components are **views**, and the top bar's left cluster doubles as their strip:

```
● 1 work   2 sessions   3 jobs   4 metrics
```

`work` (the pane grid) is first and never closable; `sessions` (§22), `jobs` (§21.11) and `metrics`
(§21.14) are views, `planes` (§10) is the fifth; a surface a command opens full-width becomes one
with a name. The active tab is
marked on three channels and colour is never one of them alone: **fill** (`theme.ui.surface.raised`
behind the label), **weight** (bold; inactive labels are `text` blended 50% toward `bg`), and a
**glyph** (`●` before the active label, `*` in ASCII, nothing on inactive ones). The index digit is
printed so `Alt+1`–`Alt+9` is learnable. Underline is rejected for tabs — the bars are one row high
and underline is this interface's link cue.

Switching: `Alt+1…9`, `Ctrl+Tab` / `Ctrl+Shift+Tab`, `:work` / `:view <name>`, or a click on the
label. A switch repaints the strip and the view in one frame, no animation, and each view keeps its
own state (scroll position, query, selection), so returning to it is instant. A view is not a modal:
the bars stay, the prompt is still reachable from `work` with `Esc`.

### 21.17 The pointer: keyboard first, mouse included (C36, D54)

C36 settles the policy: every action is reachable from the keyboard, and the pointer is a full
input — clicking a pane focuses it, clicking a backgrounded thing brings it forward, dragging moves
and resizes. This is what tmux, zellij and Textual all do; the work is in the details
(`../02-research/depth-and-mouse.md` §4, §B).

- **Reporting.** `mouse = "auto"` (default) enables mouse reporting only on a TTY, and enables
  exactly `?1000h ?1002h ?1006h`: click, button-drag, SGR encoding. It does **not** use
  crossterm's `EnableMouseCapture`, which also turns on `?1003h` — any-motion reporting, an event
  for every cell the pointer crosses. The mode is restored on exit and re-asserted after a hosted
  program that turned its own reporting off has exited. SGR 1006 is the only encoding that carries
  release-button identity and columns beyond 223.
- **A click fires on release**, and only if press and release hit the same region; a drag starts
  after one cell of movement. This is what stops a selection from also being a click.
- **Hit-testing** uses one list built during render — `Hit { rect, layer, z, id }` — searched from
  the top layer down (`modal` › `popup` › `dock` › `grid`; the bars last), with the topmost match
  winning (`Rect::contains`). A click never activates a control in a layer that is not the topmost
  at that cell, and a click on the scrim outside a modal is the modal's **backdrop action**.
- **Raising.** A click inside a `dock` float or a `popup` moves that region to the top of its layer;
  a modal is alone. Clicking a region that is *behind* the scrim brings it forward only if the
  current top layer allows it — a `popup` closes on an outside click, a `modal` in the `find` or
  `jobs` family closes (`dismiss_on_outside`), a confirmation never does.

| Target | Click | Drag | Wheel |
|---|---|---|---|
| native pane body | focus it | select text | scroll 3 lines |
| pane border / splitter | focus, arm resize | resize the split on that axis (min 20×4) | — |
| popup item | activate | — | scroll list |
| popup, outside | close | — | scroll list |
| modal inner | focus field or row (never closes it) | move a float by its header | scroll list |
| scrim outside a modal | backdrop action if `dismiss_on_outside` | — | scroll the modal |
| hosted pane, program reporting on | forwarded to the program | forwarded | forwarded |
| hosted pane, reporting off | focus only | select text | scroll scrollback |
| bar segment | open its object (session, job, dir) | — | — |
| view tab | switch view | — | cycle views |

Every row has a §21.3 key equivalent; `Esc` is always close. A mouse event is never required for any
state to be reachable.

### 21.18 Fonts and themes: the curated sets (C39, C40, D56–D58)

Round 3 settled that the program does not depend on a patched font. Round 4 adds the other half:
it *does* ship one, curated, for users who want icons — and curates themes the same way
(`../02-research/fonts-and-themes.md`).

#### 21.18.1 The font set

- **The set: 15 families plus one symbols face.** Primary: JetBrains Mono (OFL 1.1, 331k downloads,
  13.3k stars, ligatures, italic, variable). With it: Fira Code, Cascadia Code, Hack, Source Code
  Pro, IBM Plex Mono, Commit Mono, Monaspace Argon, Geist Mono, Maple Mono, Victor Mono, Fantasque
  Sans Mono, DejaVu Sans Mono, Noto Sans Mono — all OFL/MIT, all embeddable, all with
  a current Nerd Font release. Also candidates, with their licence shown (§3.3), not bundled by
  default: SF Mono and Menlo (Apple licence — usable from the user's own install, never
  redistributed), Berkeley Mono (commercial, per-seat), Monoid (no licence file — `unknown`),
  Iosevka (14.4 MB — offered on demand).
- **What ships**: `Symbols Nerd Font Mono` (2.6 MB, one glyph set for every icon — the Nerd Fonts
  project's own recommended fallback) plus the 15 families **unpatched** (Regular, Bold, Italic
  where they exist; 11–12 MB together), compressed in the binary and never touched unless the user
  asks. Patched NFM families are **not** shipped: 15 × 3 styles would be 90–110 MB. They are
  installed on request.
- **Why Symbols Only**: one face covers every icon codepoint, works as a fallback alongside any
  primary font, and avoids shipping 15 patched megafonts. It ships under OFL 1.1; the patcher and
  scripts are MIT. Two icon sets inside it — Codicons and Font Awesome — are CC BY 4.0, so the
  About screen carries the attribution line.
- **Width is not negotiable**: only the `NFM` (mono) forms are used, one cell per glyph. `NF`
  icons are ~1.5 cells wide, PUA glyphs are East-Asian ambiguous-width, and terminals disagree —
  so an icon is always one cell plus the space that follows it, and the layout never measures a
  glyph.
- **Installing** (`codex fonts install`) copies the chosen faces to `~/Library/Fonts` on macOS or
  `~/.local/share/fonts` + `fc-cache -f` on Linux, verifies with `fc-list` or CoreText, and writes a
  marker block into the terminal's own config only with consent — kitty (`symbol_map`), Ghostty
  (`font-family`), WezTerm (`font_with_fallback`), foot (`font`) — or an iTerm2 Dynamic Profile.
  `codex fonts uninstall` removes the files and the block from the backup. Nothing is installed
  silently (Q36).
- **Some terminals need none of this**: kitty, WezTerm and Ghostty (≥ 1.2.0) ship a Nerd Symbols
  fallback; foot falls back through fontconfig. iTerm2 needs Non-ASCII Font set; Alacritty has no
  symbol map and needs a patched face; Terminal.app relies on CoreText and needs a patched face
  selected.

#### 21.18.2 Choosing the tier

No terminal API reports whether a glyph was rasterised — tofu and a space look identical. So the
tier is decided by a **cascade** and confirmed by the user:

1. `glyph_profile` set explicitly → use it.
2. `NERD_FONT` in the environment, or a terminal known to bundle a Nerd fallback → propose `nerd`.
3. A parse of the terminal's config for a curated family → propose `nerd`.
4. Otherwise → `unicode`.
5. `:glyphs test` renders the tier's table on screen and asks "do you see icons or boxes?"; it also
   runs a CPR width probe (`ESC[6n` fenced by DA1, 150 ms timeout) to see whether a sample glyph
   advances one cell or two. The user's answer is final and is written to config. The prompt, the
   bars and the modal all carry a `glyphs` command so the test is one keystroke away.

The three tiers and the single meaning table are §21.13.2. `nerd` never replaces a glyph that
`unicode` draws better: the spinner stays braille, sparklines stay braille, borders stay box
drawing — icons are for nouns (folder, file, git, warning, session), never for the ramps.

#### 21.18.3 The theme set — 25, curated for how they look

C42 sets the target: about 25 themes to cover roughly nine in ten preferences, chosen for **how
they look** — soft colours, pastel palettes, an even distribution of colour, a consistent character,
professional and minimal, plus the neon register of the reference photo — with GitHub stars as a
soft, reported but not ranked signal. The set was scored on a rubric (aesthetic fit .30, coherence
.25, contrast headroom .20, distinctiveness .15, licence .10) and the top 25 kept; the whole bench
of 69 palettes is in `../02-research/data/theme-palettes.json`.

| # | id | character | mode | licence |
|---|---|---|---|---|
| 1 | `vesper` | minimal | dark | MIT |
| 2 | `kanagawa-wave` | classic dark | dark | MIT |
| 3 | `flexoki-light` | minimal | light | MIT |
| 4 | `flexoki-dark` | minimal | dark | MIT |
| 5 | `synthwave-84` | neon | dark | MIT |
| 6 | `rose-pine` | pastel | dark | MIT |
| 7 | `everforest-dark` | pastel | dark | MIT |
| 8 | `catppuccin-mocha` | pastel | dark | MIT |
| 9 | `synthwave-everything` | neon | dark | MIT |
| 10 | `gruvbox-dark` | classic dark | dark | MIT |
| 11 | `rose-pine-moon` | pastel | dark | MIT |
| 12 | `rose-pine-dawn` | pastel | light | MIT |
| 13 | `oxocarbon` | minimal | dark | MIT |
| 14 | `tron-legacy` | neon | dark | MIT port, palette CC BY-NC-SA (credited) |
| 15 | `gruvbox-light` | classic light | light | MIT |
| 16 | `catppuccin-latte` | pastel | light | MIT |
| 17 | `cyberpunk` | neon | dark | MIT |
| 18 | `nord` | classic dark | dark | MIT |
| 19 | `kanagawa-lotus` | light | light | MIT |
| 20 | `neon` | neon | dark | MIT |
| 21 | `tokyo-night-night` | classic dark | dark | Apache-2.0 |
| 22 | `tokyo-night-day` | light | light | Apache-2.0 |
| 23 | `everforest-light` | pastel | light | MIT |
| 24 | `solarized-dark` | classic dark | dark | MIT |
| 25 | `one-dark` | classic dark | dark | MIT |

18 dark and 7 light; by character 6 classic dark, 5 neon, 4 minimal and 7 that touch the pastel
register. A theme id is the `[theme] name` value; `theme = terminal` (below) is the default when
the palette can be read.

**Licence is a column, not a filter (C49).** Under §3.3 no candidate was dropped for its licence.
The 25 above are MIT or Apache-2.0 because those are the ones the rubric ranked at the top; the
non-permissive candidates stay in the bench with their licence shown and their mitigation written
down: Modus and Zenburn (GPL — separate theme file, not linked into the binary), City Lights
(CC BY-NC-ND 4.0 — optional download, no modification, no commercial terms), Monokai Pro
(commercial — user purchase), Seoul256 (no licence stated — `unknown`, user option only). They
are one `theme install` away like any bench theme. `tron-legacy` carries the CC BY-NC-SA provenance
of the Tron palette in the credits line.

**Muted is derived, never copied.** Of 36 measured palettes, 31 publish a comment colour that fails
WCAG AA on the background (12 below 3:1); only Vesper (7.28:1), Flexoki (5.19 / 4.97), Solarized
Light (4.99) and Synthwave '84 (4.66) pass. So `muted` is computed as the theme's foreground blended
toward the background until it reaches 4.5:1, and `theme check` fails any built-in whose body text
dips under 4.5:1 (Solarized Light 4.13 and Cyberpunk 4.09 are clamped, not shipped failing).

**`theme = terminal`** stays the default when the palette can be read: `OSC 10;?`, `OSC 11;?` and
`OSC 4;0..15;?` in one write, fenced by DA1, 150 ms timeout (tmux answers itself since 3.3 / 2.6;
Terminal.app does not reply), then the terminal's config file, then `AppleInterfaceStyle` and
`COLORFGBG`, then the nearest curated theme by background. The derivation clamps to WCAG AA and
derives `muted` the same way. A user's TOML theme always wins; contrast is enforced at import.

### 21.19 Motion: transitions and ambient state (new in v0.9, from C54–C55)

The research on the daemon segment applies to the whole workspace: when the TUI changes state — a
job starts, an index finishes, a pane opens, a selection moves — the change is *shown*, briefly
and consistently, never decoratively.

**What may animate.** (1) Machine progress that is genuinely in progress: a spinner glyph, a
progress percentage, a queue bar. (2) Transitions the user caused: focus moving between panes,
an overlay opening or closing, a modal appearing. (3) Arrival of new data in a live view: a metric
widget's histogram advancing, a session step appearing. **What never animates**: text content
itself, values while they are being read (no rolling digits), the bars, anything at rest, anything
that would move without a change behind it. If nothing changed, the frame did not move.

**Tokens** (durations; effects are one of: dim→normal, highlight then release, glyph cycle, wipe):

| Token | Duration | Applied to |
|---|---|---|
| `instant` | 0 ms | prompt echo, cursor moves, filter keystrokes |
| `fast` | 80 ms | selection movement, inline result swap, tab underline |
| `quick` | 120 ms | overlay fade of the scrim, glyph step |
| `base` | 200 ms | modal/overlay open and close, pane focus change, job start queued→running |
| `slow` | 300 ms | pane split/resize settle, view switch (`Alt+N`), job finish flash |
| `hold` | 600 ms | a finished job's final glyph and a changed value's highlight stay this long |
| `tick` | 100 ms | spinner cadence (10 Hz); percent text at 4 Hz, not on the tick |

Easing is the same everywhere: ease-out on arrival (fast start, gentle settle); no bounce, no
elastic, no looping decorative motion. **Rendering must be differential**: a 160×50 true-colour
frame is ~296 KB, so a full repaint at 60 fps would be 17.4 MB/s while a one-cell diff is 61 B
(measured here, 4,858× smaller); the renderer draws only changed cells and a governor drops the
spinner to a static frame when a frame cycle slips. Flashes follow WCAG 2.3.1 — at most three per
second, no large-area luminance swing — a braille cell is safe, a full-bar inverse pulse is not. Progress glyphs cycle through a fixed, legible braille set;
a finished job shows its final glyph for `slow` and then stops. Colour transitions interpolate the
theme's accent toward the rest colour over `fast`; a finished job flashes the accent at most once.

**Reduced motion.** There is no terminal standard for it (`NO_COLOR` is colour only, `TERM=dumb`
has no cursor addressing; VS Code's terminal-tab animation toggle is the nearest prior art), so
it is ours: `motion = reduced` (config, plus automatic when `TERM=dumb`, `NO_COLOR`, a non-tty, or
a slow link) turns every animation into a state change: spinners freeze on a static frame (never
a new glyph — `◌` stays "stale", `⧗` stays "queued"), transitions become instant, pulses become a
single highlight. `motion = full` is the default;
`motion = minimal` keeps only spinners. The daemon segment and every other animation obey it.

**Determinism.** Animations are driven by a virtual clock in tests: a snapshot at tick *n* is
reproducible, and the test suite includes the before/after frames of each transition. No animation
is allowed to change what information is on screen — only when it appears and how it is shaded —
which is what makes the reduced mode a drop-in replacement.

---


## 22. Sessions: the journal (new in v0.4, from C24–C27)

> **In brief** — *Concept:* sessions: what a session is, the record, the file, the preamble card, the write path and crash recovery, redaction, query-first-preambles, what is not stored, permissions, relations to other records, format stability · *Basis:* C24–C27; the session-journal research (Claude Code, Codex, JSONL practice) · *Stance:* files are the source of truth; the index and SQLite are rebuildable caches; the preamble is self-sufficient · *Implementation:* append-only JSONL with an 8 KiB card, digest footer, `F_FULLFSYNC` at commits, torn-tail recovery · *Edges:* capture levels full/meta/off; private sessions; re-scrub on export

The program keeps three records of what happened: the **audit log** (§24.6) records mutations, the
**snapshot store** (§24.6) records file bytes, the **index** (§25.4) records the machine. None of
them records the *conversation* — what was asked, what was looked at before the answer, what an
agent tried and abandoned, which plan failed and which succeeded. Round 3 asked for that record,
and for it to be rich enough to be useful later without the program running: **sessions**
(`../02-research/session-journal.md` is the research behind the format).

A session is an ordered journal of **steps**. A step is one act by one actor — the person at the
prompt (`user`), an agent over MCP (`agent:<id>`), or the system itself (a watcher firing, a job
finishing). A session is the unit of memory: it is what a human re-reads, what an agent is given
as context, and what the find modal's fourth section searches.

### 22.1 What a session is, and what is in one

| Property | Value |
|---|---|
| Identity | `session.<id>` — a cell (§7.4), with facets: `@started`, `@ended`, `@cwd`, `@project`, `@steps`, `@tags`, `@topics`, `@outcome`, `@size`, `@path` |
| Kinds | `repl` (a TUI session), `agent` (a session driven over MCP), `mixed` (both actors in one stream — the normal case: an agent works while the person watches) |
| Actors | `user`, `agent:<id>`, `system`; each step names one |
| Lifetime | opened when a workspace session starts (`codex tui`, an MCP connection, `codex session new`); closed on exit, idle timeout, or explicitly |
| File | one file per session, append-only while open; the source of truth (§22.3) |
| Scope | one machine, one uid, one cwd at open (the cwd may change during the session; each step records its own) |
| Unit | the **step** — the only thing a step never is: a bare keystroke (a hosted program's keys are never stored, §22.8) |

**Steps are the harness part.** Everything that happens between the question and the answer is
recorded: the resolve that found nothing, the recall that found three, the plan that was refused
by the gate, the retry. A session that contains only prompts and outputs would be a chat log; a
session that contains the steps is a trace — what an agent's retrospective needs, and what a
person means by "what did I actually do here".

### 22.2 The record

The record's kinds, and what each carries:

| Kind | Written by | Carries |
|---|---|---|
| `session.open` / `session.close` | the session itself | id, cwd, project, uid, host, tty size, reason for close, outcome |
| `prompt` | user or agent | text, mode (prompt/modal/script), context (cwd, shell, cwd-epoch) |
| `eval` | system | the parsed form, the cell addressed, the value type |
| `output` | system | the rendered text's digest and length, rows, truncated flag, the envelope error (if any) |
| `call` / `result` | agent | tool name, typed arguments, `ttlMs`, grant used; the result envelope's status, error code, row count |
| `plan` / `refuse` | agent or user | plan id, target file/layer/anchor, the diff's digest; on refusal the gate's reason |
| `confirm` / `commit` / `undo` | user or system | who confirmed, the confirm token (never the token bytes — its id), commit id, the snapshot id |
| `exec` (job) | system | job id, argv, pid, cwd, duration, exit, bytes (progress samples are **not** recorded, §22.8) |
| `host.start` / `host.exit` | system | tool, argv, mode (relay/handover), exit, duration |
| `note` | user | free text attached to the session at a point in time ("this is the one where fish PATH broke") |
| `annotate` | user or agent | tags, topics, a summary paragraph — the human/agent layer over the machine one |
| `error` | system | code, message, span (if a parse), the call that produced it |

Common fields on every record: `seq` (monotonic per session), `ts` (RFC 3339, ms), `actor`, `kind`,
`cwd`, `pid`/`ppid` (for `exec`/`host.*`), `epoch` (the graph epoch at that moment, §9.2), `dur`
(ms, where the kind has a duration), and `refs` (ids of plans/commits/jobs this step points at).
Large payloads are referenced by digest, not inlined: a preview, a diff, a snapshot.

The schema is a **closed vocabulary of kinds**. A reader that meets an unknown kind skips it (and
says so); a writer never invents one without a format bump.

### 22.3 The file

```
<id>.session
┌────────────────────────────────────────────────────────────────┐
│ line 1: the preamble (card) — fixed 8 KiB slot, JSON, padded   │ ← read this and you know what
│         {"format":"codex-session/1","id":…,"status":"open"}    │   the session is about (§22.4)
├────────────────────────────────────────────────────────────────┤
│ line 2..n: records, one JSON object per line, appended         │ ← stream; a torn last line
│ {"seq":1,"ts":"2026-12-20T17:02:11.412Z","actor":"user",…}     │   is discarded, not fatal
├────────────────────────────────────────────────────────────────┤
│ footer: {"end":<offset>,"records":<n>,"sha256":"…"}           │ ← written at close; absent if
└────────────────────────────────────────────────────────────────┘   the session never closed
```

- **Where.** Default: `~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` — under the
  user's state directory, partitioned by date, named by start time and a ULID, one file per
  session, permissions `0600` in a `0700` directory. Optional project-local
  `<project>/.codex/sessions/` when the user sets `sessions.location = "project"` or runs
  `codex session new --here` (D41; Q25). The machine daemon never reads a user's session directory.
- **The preamble is rewritten in place.** It is written at open with what is known (who, when,
  where) plus placeholders, and rewritten at close with the full card — same fixed length, so the
  rewrite is an `pwrite` of 8 KiB at offset 0, and the records after it are never moved. A session
  read while still open has a coarse card and `status:"open"`. An open session that runs long also
  **appends a `preamble` checkpoint record** (counts, latest outline, current summary) every 64
  steps or 5 minutes; the head card names the newest one in `checkpoint`, so a reader of a still-open
  session can see the fresh summary without parsing the tail — last valid checkpoint wins, exactly
  the pattern the research recommends (`../02-research/session-journal.md` §8).
- **Rotation.** A session that reaches 64 MiB, or crosses UTC midnight, continues in
  `<id>.1.session` (then `.2`); the first file's card carries `next: "<id>.1.session"` and the
  continuation's card carries `resumed_from`. Most sessions never rotate; an agent left running for
  a day does. A resumed session never replays its own records: the writer continues at the last
  `seq` and a duplicate `(session, seq)` is rejected, which is the lesson from harnesses that
  re-append a transcript on resume (Claude Code) and therefore need a `uuid` dedupe.
- **The footer is the close record.** `end` is the byte offset of the end of the records, `records`
  the count, `sha256` the digest of the record bytes. A missing footer means "did not close
  cleanly" — the session is still readable up to the last complete line. A reader opens by
  truncating a torn tail (last byte not `\n`) to the last newline, treats an unterminated parseable
  tail as provisional, and — if a line in the middle is corrupt or a `seq` is missing — keeps
  reading, flags `corrupt_at`, excludes the damaged records from counts, and never rewrites history.
- **Compression is a setting, not a default.** `sessions.compress = "zstd"` (seekable frames, one
  frame per 1 MiB of records) for archived sessions; the default is plain JSONL because the
  files are meant to be `grep`-able and human-readable (D40).
- **Size.** The card is at most 8 KiB; a 1,000-step session is ~0.3–1 MB of JSONL. A session
  directory of 10,000 sessions is ~2–6 GB — the reason for a retention default (Q27) and for the
  catalog (§22.7).

### 22.4 The preamble — the index card

The card is the answer to "what is this session about?" without opening it. It is the unit that a
query reads first, and the only part that is indexed eagerly.

| Field | Example | Purpose |
|---|---|---|
| `format`, `version` | `codex-session/1` | compatibility (§22.11) |
| `id`, `status` | `01jg7k…`, `open`→`closed` | identity, completeness |
| `created`, `closed`, `duration_s` | RFC 3339, seconds | time filters |
| `identity` | `{uid, user, host}` | whose, where |
| `actors` | `{user: 12, agent:claude: 40, system: 9}` | user vs agent vs both filter |
| `cwd_start`, `cwd_end`, `project` | `/Users/mds/codex-engine`, `{root, git_branch, head}` | location filter |
| `shells`, `toolchain` | `fish 4.8`, `rust 1.83` | context |
| `agents` | `[{id, kind, model, version}]` | who the agent was, if any |
| `counts` | `{steps, prompts, evals, calls, plans, commits, errors, hosts}` | "how much", and filters |
| `outcome` | `ok` · `error` · `refused` · `incomplete` | last step's status; the first thing to look at |
| `tags` | declared + derived (`fish`, `path`, `edit`, `recall`) | slice by intent |
| `topics` | top-N terms with weights, from the step text | what it was about, without a model |
| `entities` | top cells, files, components, domains touched | "the session that changed `comp.fish`" |
| `mutations` | `{n, files, layers, undoable}` | did anything change |
| `summary_short` | one line, ≤ 200 chars | the list row |
| `summary_long` | ≤ 1,500 chars | the preview pane |
| `outline` | `[{heading, seq, offset}]` | jump into the file without scanning |
| `digests` | `{records_sha256, size}` | integrity |
| `redactions` | count | honesty about what was removed (§22.6) |
| `location` | path of the file | index entry |

How the fields are produced: counts and entities are **computed** from the records (not
prose); tags are declared (the user's `annotate`, a recipe's domain tag) plus derived from entities;
topics are the top terms of the session's text under the same tokenizer the index uses; summaries
are either **heuristic** (first prompt line + outcome + mutation counts) or **model-written**
(if the user enabled it, and then `summary_src:"model:<id>"` is recorded — a card never claims a
model summary is a computed fact).

The card must be **self-sufficient**: an agent that is given only the card can decide
whether the session is worth loading, and a person can recognise "that was the fish PATH one" from
`summary_short` alone.

### 22.5 Write path: memory, flush, crash

The live session lives in the worker; the file is a sink, not the working state.

| Aspect | Rule |
|---|---|
| Buffer | steps are appended to an in-memory ring as they happen; the interactive path never touches the disk |
| Flush | a writer task batches: **≤ 250 ms** or **≤ 64 KiB** of records, whichever first, one `write` per batch (NFR23) |
| fsync | at turn end, at `commit` (the write gate already fsyncs, §24.5), at `session.close`, and at most once a second or 1 MiB while a long turn streams — **not** per record; `F_FULLFSYNC` is the turn-end barrier on macOS; the directory is fsynced once when the file is created; fsyncs are grouped per wakeup |
| Crash | the last batch may be lost (≤ 250 ms of steps); a torn last line fails JSON parse and is truncated by the reader; the digest footer is checked by `codex session check`; a session without a footer is `incomplete`, which is a normal state, not an error |
| Concurrency | one writer per file; user and agent steps share the stream and are ordered by `seq`; the order is what happened, not two logs interleaved by wall clock |
| Durability of mutations | unaffected: a committed write is in the audit/snapshot path already; the session records the *interaction*, and a lost tail never loses a commit's facts |

An intentionally simple rule, because the journal is a record: **the session is best-effort, the
mutation is not.** A crash may lose the last quarter second of what you typed; it will not lose
the write you confirmed.

### 22.6 Redaction and capture levels

- **`@secret` values are never written** — the same rule as the audit log (§19.5), applied at the
  record boundary. A step that used a secret records that a secret was used, not which.
- Patterns for things the program does not know are secrets (token-shaped strings, private keys,
  `Authorization:` headers) are redacted by the shared scrubber; the card's `redactions` count
  says how many.
- **Capture levels** (`sessions.capture`): `full` (default: text, values by digest, timings),
  `meta` (kinds, timings, counts — no text), `off` (no file). A session can be started private:
  `codex tui --private` writes `status:"private"` and no records beyond counts.
- Exporting a session re-applies the scrubber to the exported file — an export is a second chance
  to leak, so it is not a trust boundary that inherits.

### 22.7 Query: preamble first, load second

The query flow round 3 asked for, stated as a contract:

```
1  enumerate          read catalog.jsonl (one line per closed session) — or, if absent,
                      read the first 8 KiB of each .session file
2  filter on cards    dates · actor (user | agent | both) · location (cwd, project, path)
                      · tags · topics · counts · outcome · text (substring/regex over the card)
3  rank               recency, match quality, optionally semantic (same embedder as §25)
4  select             k sessions, or all matching
5  load               stream only the chosen sessions; use outline offsets to jump
6  interrogate        show in a session pane; or hand to an agent as context, bounded
```

- **The catalog** is a derived convenience: `sessions/catalog.jsonl`, appended with one card-lite
  line per session at close (`id`, dates, cwd, project, counts, outcome, tags, topics,
  `summary_short`, path). It is rebuildable from the files by one pass (`codex session reindex`), and
  it is never the source of truth. A `sqlite` or `tantivy` index over cards is a cache in the same
  sense (D40): allowed, never required, always rebuildable.
- **The surface is the language.** Sessions are cells (§22.1), so `session.find(…).take(5)` and
  `session.<id>.steps` are ordinary expressions (§8) and ordinary agent calls (§17.2) — the same
  resolver, no second query language. The find modal's fourth section (§21.9) calls the same
  function.
- **What a query returns** is a list of cards, not text — a UI decides what to show; an agent
  decides what to read. Loading a session is a second, explicit call, so a `session.find` never
  accidentally streams megabytes into a context window; the agent's `sessions.get` takes
  `{id, range?}` or `{id, kind?}` or `{id, around: seq}`.
- **Cost**: reading a card is a single 8 KiB read (~50 µs warm); 10,000 cards is under a second
  cold and well under 100 ms from the cached catalog (NFR25).
- **Full text** is the one filter that cannot use cards alone. Until a derived index exists, the
  implementation is `rg -F --json` over the path/date-filtered JSONL (the `rg` provider is already
  the plan for `fs` search, §7.3), then `jq`-style reduction inside the worker — no new index, no
  corpus to keep warm. A rebuildable **SQLite FTS5** (external-content) index is added only when
  cards or `rg` pass roughly 1–2 GB, thousands of sessions, or need ranked/faceted analytics;
  Tantivy if BM25 matters (`../02-research/session-journal.md` §8).

### 22.8 What is deliberately not stored

- **No keystrokes into hosted programs** and no screen bytes: a host pane's session is its
  `host.start`/`host.exit` records. Optional `--record-pty` on that pane writes a separate
  sibling `.cast` file (asciinema's format, so other players can read it) and says so in the card.
- **No progress samples for jobs**: a job's record is its `exec` step with the final counts. The
  metric history ring (§21.14) is memory, not a journal.
- **No full file contents**: digests, diffs and snapshot ids. The snapshot store has the bytes.
- **No metric samples, no terminal frames, no index internals.**
- **Nothing typed before `Enter`** — a prompt line is recorded when submitted, not as it was edited.

### 22.9 Permissions, privacy, grants

The journal is the most personal artefact the program in the machine: it contains commands, paths
and mistakes. Three rules:

1. **Owner-only.** Files are `0600` in a `0700` tree under the user's state directory; the machine
   daemon (`codexd`) never opens them; a worker reads only its own uid's directory (§19.9 applies).
2. **Querying is a granted capability.** An agent may read sessions only if its grant says so
   (`sessions.read`), and the grant is per agent and per sid — the default is none. The user's own
   prompt (TUI, CLI) needs no grant.
3. **Loading is bounded and visible.** When an agent is given a session as context, the step
   records the ids and byte counts it received, and the card of the *current* session records
   what was read — a journal that reads other journals is still a journal.

### 22.10 Relationship to the other records

| Record | Holds | Link |
|---|---|---|
| session steps (§22.2) | interactions: prompts, calls, plans, notes | `refs` → plan/commit/job ids |
| audit log (§24.6) | mutations: what changed, by whom, when | each entry names its session and seq |
| snapshot store (§24.6) | file bytes before and after | a `commit` step names the snapshot |
| recall index (§25.4) | machine content, searchable | untouched: sessions are not embedded into it by default (Q31) |

A session card that lists `mutations: 3` is a promise that three audit entries say so; that is
checkable, and `codex session check --links` checks it.

### 22.11 Format stability and import

- **Versioned, additive.** `format: "codex-session/1"`; a reader ignores unknown fields and unknown
  kinds; a breaking change bumps to `/2` and the reader understands `/1` forever.
- **Import is first-class.** Sessions from other harnesses (Claude Code's `projects/*.jsonl`, Codex
  CLI `sessions/**/rollout-*.jsonl`, asciinema `.cast`) can be imported as read-only sessions with
  `provenance: "import:<tool>"`, their card computed and their records mapped best-effort. Imported
  sessions are searchable and loadable like any other; they are never written to again (R74).
- **Export** writes the same JSONL (or `.cast` for recorded host panes) so a session can be read by
  `jq`, `ripgrep`, or another tool: the format's first audience is not this program.

---


## 23. The agent surface, end to end

> **In brief** — *Concept:* an agent turn end to end: connect, discover, ask, read, write, follow, report; what the agent is given and denied; where the person's path differs · *Basis:* C4, C77, D15, D121; the MCP revision of D18 · *Stance:* the agent is a client with a token and grants, not a shell · *Implementation:* one code path with the TUI; JSON instead of ghost text · *Edges:* delegation with a budget is sketched, not specified

The agent is not a special mode of the system; it is a client with a token, grants and a session
(§19.2). This chapter follows one agent turn through the surfaces, and lists what the agent is
given, what it is denied, and where a human would do something different.

### 23.1 The turn

1. **Connect.** The client presents its token over the local socket (or stdio for an MCP client
   launched by the harness). The daemon looks up the agent record: identity, grants, session
   binding. A token from another host is refused; an unknown token is refused without a hint
   (§19.2).
2. **Discover.** The agent lists tools, resources and prompts (§17.2). The tool list is the same
   schema the TUI uses; the resources are cells, cards and saved chains.
3. **Ask.** For a sentence the agent calls `intent.plan({text, session})` and receives the
   intermediate response (§16.12): resolved slots, alternatives, open slots, the partial plan. It
   may then call `intent.run` with chosen values pinned — or answer an open slot with `ask` if its
   grant allows the read.
4. **Read.** Typed calls (`fs.find`, `sys.memory`, `net.ports`) are cheaper and more precise than
   language for an agent that knows the schema; the tool list is the grammar.
5. **Write.** Any write is a contract in `mode: apply` with the agent's grant checked per root and
   operation. A write outside the grant returns `E_GRANT` with the grant that would be needed; the
   agent can surface that to the user (who may issue a one-shot token) rather than ask for a
   password.
6. **Follow.** `contract.watch(id, since)` streams node states; a dropped connection is resumed by
   id, never by re-sending. The result chain is the agent's evidence: per-node state, `out`, the
   evidence sample, the postcondition, and the undo handle.
7. **Report.** The agent's own reply is its prose; the daemon's record is the txn and the journal
   entry, which the agent may cite by id.

### 23.2 What the agent is given, and what it is not

| Given | Not given |
|---|---|
| the same tool schema as the person, plus `intent.plan/run` | a shell on the host by default |
| the result chain with `uncertain` distinguished from failure | the contents of files outside its grants |
| the intermediate response: alternatives and open slots | permission to fill an open slot silently |
| a session id and a resumable contract id | an unbounded loop: chains carry budgets and `E_TOO_MANY` |
| `capability.*` and `pkg.*` as ordinary reads | a licence-filtered view: licences are columns (§3.3) |

### 23.3 Where the person's path differs

A person at the TUI types a sentence at `?` and sees ghost text and a popup; the agent receives
the same lists as JSON. A person confirms a write with a key; an agent confirms with its grant or
with a one-shot confirmation token bound to the plan hash (§19.2). A person can watch the chain in
the workspace's progress pane; an agent gets the stream. Everything else — the graph, the
candidates, the plan, the verification — is the same code path, which is P3 made concrete.

### 23.4 What this enables that was not obvious

- **Audit for free**: every agent action is a contract, so the journal is a complete record of what
  it did, in a form a human can replay.
- **Agents as users of chains**: an agent that has seen `chain.photo-import` succeed can propose it
  by name for a new folder, with the chain's parameters typed.
- **Delegation with a budget**: a contract can carry a spend/attempt budget and a deadline, so a
  parent agent handing work to a child gets a bounded job rather than an open-ended shell.

---


---

