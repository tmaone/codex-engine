# Review round 2 — the workspace

Comments on v0.2, given as one continuous message after the round-1 revision was published. They
are about the terminal workspace: what a person sees, keys, panes, bars, search. Round 1 covered
§1–§6; this round goes further — it revises a v0.2 decision (D29), adds a chapter (§15) and adds
requirements, NFRs, decisions and questions. Numbering continues at C16.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C16 | Some tools are excellent *for the user* and should not be omitted or demoted for having no JSON; the program should be ever inclusive — `dua`, `fresh` and the rest — to bring a cutting-edge UI/UX | Replace "output class decides the wrapper" with **roles**: data, display, host. A tool is never sidelined for lacking a schema; exclusion is an explicit recorded decision | §9.7 rules rewritten; D29 revised; R44; registry `role` field | §9.7, §15.5 |
| C17 | How do we capture/embed advanced TUIs in our workspace — spawn in a pty in a pane with its own dimensions, pass keys through, hand back on exit; fallback: the tool replaces our TUI and returns control | Two hosting modes, relay (default) and handover (fallback); both specified; per-tool capability policy | New §15.5; R45–R46, R55; D32 | §15.5 |
| C18 | Multiplexing as a first-class citizen with zero upfront learning: arrows, Ctrl+C, Tab for next pane, Ctrl+arrows — effortless but proficient; tmux's setup burden is the barrier | Default key map with no prefix, passthrough by default, pane nav on Ctrl+arrows; discoverable hints | New §15.3; R47; D33 | §15.3 |
| C19 | Contextual micro-panes: when something happens (ports/sockets of a process, IO on a mount during a copy, a search, a git/diff operation) a small auto-spawned pane shows that activity — generalised as far as possible | A declarative trigger → micro-pane model, built-in rule catalogue, lifecycle, anti-nag rules, user-defined triggers | New §15.6; R48; D34 | §15.6 |
| C20 | Top and bottom status bars, futuristic/minimal/themeable: cwd, shell, processes, pids, cpu/mem, program state, time, host, pkg manager (brew/nix/apt and current settings), active toolchain (rust/clang/llvm), dirs/files/sizes, git state; minimal but useful defaults, user-tailorable | A segment registry shared by both bars, each segment declaring source, refresh class, cost; default layouts at 80/120 cols; domain-derived segments first | New §15.7; R49, R56; D35; NFR19 | §15.7 |
| C21 | Ghosted autocompletion; Ctrl+F search; **one** search across bins/configs/paths/files in three pane sections (bins → configs → paths/files), Tab cycles sections, arrows browse, dots narrow, nested config of a not-yet-dotted binary reachable, and inline value editing from the modal (current value, allowed options, free/enum/switch, docs above the value) — backend available to the agent too | The find modal: sections, keys, narrowing by dot, preview, schema-driven inline editor staging through the write gate; same calls for the agent | New §15.9; R50–R51; D36, D37; and the ghost/prompt part of §15.3 | §15.9, §15.3 |
| C22 | The whole workspace: complete, minimal, no clog; visually appealing with themes; inclusive but not more than the community expects; configurable by anyone with near-zero effort; panes appear/animate fluently; idle is quiet; progress widgets for anything, Finder-like copy sheets | Theme system with semantic tokens and built-in palettes; update classes and idle rule; animation policy; job/progress model; R52–R54 | New §15.8, §15.10, §15.11; D38, D39; NFR17–NFR22 | §15.8, §15.10, §15.11 |
| C23 | Research this deeply across the internet — compare TUI paradigms, examples, setups — and improvise/improve as far as possible, with grounded opinions and recommendations; aim to exceed expectations; not a TUI designer, so be open-ended | Separate research annex; recommendations in the spec are anchored there, with the alternative kept | `../02-research/tui-paradigms.md`; §15 states its sources per subsection | whole §15, annex |

## Positions taken that you may want to overturn

1. **One chapter, not new domains.** The workspace is written as §15 (sections 16–22 renumbered by
   one), because everything in it is presentation and interaction, not data. If you would rather
   keep numbering frozen, say so — the content does not depend on where it sits.
2. **Our own pane engine, not tmux as a backend.** The key map is ours; the terminal-multiplexer
   internals (pty per pane, emulator model, resize, focus) are ours too. tmux's *control mode* is
   kept as an optional escape hatch only (C17's "fallback" is a full-screen handover, not tmux).
3. **Relay is the default, handover the fallback** — as you said; per tool, the host registry decides
   (`yazi`, `lazygit`, `htop` relay; anything that needs graphics, exotic input or hits a known
   breakage hands over). A user setting can force either.
4. **No prefix key by default — with a probe and a prefix fallback.** Ctrl+arrows/Tab/`Ctrl+C` as you
   proposed; `Ctrl+g` locks; but the research showed macOS Mission Control never delivers
   `Ctrl+arrows` and Alt is not Meta in Terminal.app, so a startup probe offers the `Ctrl+b` preset
   when it fails (Q19).
5. **Micro-panes are on by default but quiet**: they appear, do not take focus, and dismiss on
   completion unless pinned; a suppress-list is part of the rule language (Q21 asks if default-on
   is wanted).
6. **Theme tokens are semantic, not raw colours**, and the built-in palettes are attributed ports of
   community schemes (Catppuccin, Tokyo Night, Rose Pine, Gruvbox, …) rather than new inventions.
7. **Progress for our own operations is native** (the job model, `indicatif`-style); Finder-like
   sheets are a *presentation* of the same job, not a separate subsystem.
