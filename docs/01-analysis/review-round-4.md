# Review round 4 — corrections to the visual language

Given as one message after v0.4 was committed. It is a set of corrections and supersessions to
§15.13–§15.15 (round 3's visual decisions): depth, dimming, gradients, the pointer, rounded and
finer glyphs, embedded fonts, curated themes. Numbering continues at C33.

| # | The comment, compressed | My reading | Change | Where |
|---|---|---|---|---|
| C33 | Gradients and shadows where they make sense: distinguish fronted panes, inputs, search, popups, modals; temporarily backgrounded components reflect front/back by gradients or mild toning down; similar in the search pane; clear distinctions in tab-switching between the program's components; "not exactly shadows but a pleasing and visually appealing effect" | A **depth model**: layers, a backdrop treatment, a gradient token per surface, and a view strip whose active tab is unmistakable | **new §15.16**; R76–R79; D51–D53; NFR30 | §15.16 |
| C34 | Status bars excluded — they stay evident; but when a job runs and we wait for it in the foreground, the workspace can be toned down to distinguish the foreground job from the workspace it came from | The bars are layer 0 and never dimmed; a foreground job raises the job's surface and tones the workspace below it | §15.11, §15.16; R80 | §15.16.3, §15.11 |
| C35 | When jobs dispatch: the top-left process indicators show and update — the root process and a concise rolling summary of the children; also, in the top-left border region of the dispatched job's floating output, job attributes | Two readings of the same facts: a top-left foreground slot (root + rolling children) and the header of the floating job pane | §15.11, §15.7; R81–R82 | §15.11 |
| C36 | Agrees with floating modals; keyboard first but mouse included: clicking parts of the workspace shifts focus to the corresponding job/pane/floating pane, or brings a backgrounded one forward; "kind of a GUI manipulation" | Pointer is a first-class input: hit-test, click-to-focus, click-to-raise, drag, wheel | **new §15.17**; R83–R84; D54; NFR31 | §15.17 |
| C37 | Single vs multi dash: either will do; more options to choose from, context-appropriate | Border sets are a catalogue, not two presets; each token names its family and weight | §15.13; R85 | §15.13 |
| C38 | Likes the glyphs; revise the ASCII-first reading — he meant **glyphs**: elegant, clean, minimal, everywhere; spinners, progress, mildly rounded corners; finer detail rather than rough | Unicode glyphs are the default floor; ASCII is the last resort; rounded is the default corner; finer ramps for progress and sparklines | §15.13 rewritten around tiers; D55; Q34 | §15.13, §15.14 |
| C39 | Nerd Fonts become possible: a curated selection (not all), embed them so they are available at invocation; if the terminal supports them we win, if not we fall back to the glyphs; the glyph style is the lower boundary, not plain ASCII; metrics; the best 10–15–20 | A **font set** curated by licence and adoption, shipped with the program, installed on request; tiers `nerd` → `unicode` → `ascii` | **new §15.18**; R86–R88; D56–D57; NFR32 | §15.18 |
| C40 | Themes: the most visually appealing, uniform, semi-defaultly chosen to capture 60–70% of the user base; additions always specifiable | A curated default set of six families + the terminal's own palette as a theme (`terminal`), derived by querying the terminal | §15.8 + §15.18.3; R89–R90; D58; Q35–Q36 | §15.8 |
| C41 | Exemplars: `┄`, `⠋⠙⠹⠸⠼⠴⠦⠧`, `░░░░`, and fine-grained sparklines instead of bold ones, across the board | Braille/fine ramps everywhere; the block-eighth ramp survives only as the `blocks` profile | §15.13, §15.14, §15.11 | §15.13.2 |

## What this round overturns from round 3

1. **"ASCII-first with Unicode upgrade" → Unicode-first with ASCII fallback.** The `blocks` profile
   stays, `unicode` (braille, rounded corners, fine blocks) is the default, and a third tier `nerd`
   (curated icon font) sits above it (C38, C39). D48 rewritten; D56 added.
2. **"The default border is `single` with a heavy focus frame" (Q30 proposal) → `rounded` is the
   default**; sharp single/double remain as selectable families (C38, C37).
3. **"No shadows" → a depth system.** Still no *cast* shadows by default; depth is shown by a dimmed
   backdrop, a surface gradient and frame weight. A soft shadow is an optional token (`depth.edge`),
   off unless a theme asks for it (C33).
4. **"The bars are always on screen, nothing above them" → the bars are layer 0 and never dimmed;
   a foreground job dims the workspace, not the bars** (C34).
5. **Histogram cells `▁▂▃▄▅▆▇█` → braille sparklines by default**, blocks only in the `blocks`
   profile (C41).

## Open questions this round adds

Q34 which glyph tier is the default on a terminal that does not declare support (recommendation:
`unicode`; `nerd` only after `:glyphs test` or an explicit setting). Q35 which six themes are the
default set (recommendation from the research). Q36 whether the program may install fonts into the
user's font directory (recommendation: on request only, never silently).
