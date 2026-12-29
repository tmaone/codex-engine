---
id: "SR-09"
type: "sr"
title: "Dual traversal: one location cursor, two notations (graph dots, fs slashes) (draft \u00b7 open) (2026-12-28)"
status: "folded"
since: "v3.11"
---

**Owner's words (summary).** "dual-mode traversal on the REPL — one systemic, where we navigate root to
sub-tree nodes using the dot notation (`sys.devices`; `ls` gives the nodes of the devices;
`programs.something` enters the sub-domain or sub-graph) and then the corresponding operations,
actions, verbs become available while in that particular sub-domain — filesystem navigation but for
our whole platform. The other mode is the filesystemic one — slashes as in bash/fish — offering as
many as possible of the luxuries (cd, ls, …). `ls` may be systemic-based or, more advanced, eza-based
… navigation shall be fluent and effortless, simple when necessary, advanced if wanted … look and
feel as close to the platform as possible, not deviating a lot from traditional shell navigation."

**What the spec already has.** `ctx.cwd` (§7.10: `cd` changes it; resolution order alias → cwd +
suffix → unique prefix; interactive prompt only; cwd is binding, history is suggestion);
`ctx.aliases`, `ctx.history`; §8.10 **T4 prelude verb "plus the contextual verbs of the active
domain (listed, not guessed)"** — the active domain is named but not defined; the 15 root domains
(`sys env fs bin config shell pkg comp ctx fn jobs dev container net`); §21.1 the prompt pane and
top-bar place cluster; §21.15 the two-gutter echo.

**Consultation (parent, 2026-12-28) — proposal:** one cursor `ctx.loc` (a location is a cell path —
including `fs."…"`), two notations (graph dots, fs slashes), `ctx.cwd` stays the fs directory,
`ctx.prev` for `cd -`, `ctx.stack` for pushd/popd; prompt shows the location with a kind glyph;
`ls` = the prelude `list` verb (alias) returning a typed Table, presenters table/long/tree/json
(eza-style is a presenter, not a different meaning); contextual verbs = the prelude/domain verbs and
capabilities applicable to `ctx.loc`, listed and marked `context`; `cd sys.devices`, `cd ..`, `cd -`,
`cd /path`, `cd ~`, `cd fs."…"` all set the same cursor; `pwd` reads `ctx.cwd`. Interactive only
(§7.10 round-14 rule) — scripts stay rooted. `ls --all` shows gated/conflict/ghosted (§Q104).

**Owner's follow-up (2026-12-28).** Likes the complements; unsure about aliasing for now; wants
**trees rendered in the workspace**, **sub-tree nodes collapsing into elements that give a rough idea
what lies inside the sub-tree**; graphs promoted in the workspace but not exaggeratedly — expected,
adequate information, expandable if wanted; aesthetically in line with the workspace philosophy; the
prompt prefix: the right arrow may be confused with redirects → **one glyph for graph, one for fs**,
and the combined case reflected in the workspace adequately; cwd/fs already there, the graph was
missing.

**Proposal (parent, 2026-12-28).** Two glyphs added to §21.13.2: **graph location `▦`** (ascii `g`),
**fs location `▸`** (ascii `f`); prompt `▦ sys.devices ❯` / `▸ ~/codex-engine ❯`; combined
`▦ sys.devices · ▸ ~/codex-engine ❯` (active location first, the other dim); echo line of §21.15 uses
the same prefix. View pane = tree of the location (header `▦ sys.devices · 6 children [live ●]`),
rows: branch `├─ └─ │`, collapse `›`/`v`, kind glyph `●` dir/node `○` leaf, `◇` unmanaged, `◌` stale;
collapsed row carries a one-line summary of the subtree (count + kind mix + 1–2 names, from a cached
aggregate, no full walk) — e.g. `› net.ports  6 ports · 2 hardware`; expand `→`/`Space`, enter
`Enter` (sets `ctx.loc`); flat `ls --style=table|long|tree|json` is the same listing as presenters;
top-bar place cluster gains the graph location segment when set; per §21.13: glyphs only from the
table, one annotation column, facets/claims/tier in the preview not in rows.

**Owner's answers (2026-12-28).** Glyph pair `▦`/`▸` liked; collapsed summary liked, but the summary
should mention/summarise the n+1 sub-sub-domains (the grandchildren) so one can anticipate the
branches; Enter/Space split reasonable; the combined prefix is too long for one REPL line — the REPL
may render a two- or three-line prompt (the two locations stacked), leveraging the multi-line for
autosuggestions, completions and inline highlighting; depth 2, the second level summarised.

**Proposal (parent, 2026-12-28).** Collapsed row = `› name  N kids · {grandchild sample}` — count by
kind plus up to 3 grandchild names in braces (dim); uniform children collapse to a pattern
`6 × {hardware mac device}`; the sample is the first to elide on narrow widths, then the kind counts,
the count stays. REPL prompt block: line 1 `▦ sys.devices` (only when a graph location is set), line
2 `▸ ~/codex-engine ❯ <input>` (fs only → one line), continuation of a multi-line input keeps the
location header sticky; a dim hint row beneath (completions/hints) when it has content; TUI keeps the
top-bar segment + prompt pane. Default depth 2 = location's children as rows, each collapsed with its
shape hint.

**Owner's nod (2026-12-28).** "Yes fold it, that's what I want."

**Status.** folded in v3.11 — §7.10 `ctx.loc`/`ctx.prev`/`ctx.stack`; §8.10 active domain + contextual verbs; §21.4 view-pane tree with shape hints, depth 2; §21.7 `loc` segment; §21.13.2 glyphs `▦`/`▸`; §21.15 echo prefix; §21.20 location cursor + REPL prompt block.

---
