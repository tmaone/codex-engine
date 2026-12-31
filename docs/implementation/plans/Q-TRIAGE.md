# Q-TRIAGE — the 106 open questions, with a recommendation each

**Status (2026-12-31): decided.** Under the owner's delegation the researcher closed all 106
questions on these recommendations — records D317–D325, the Q records are `closed`, and Annex F's
'Decides' column points at the D records. Preference-based amendments can still be made: change
the D record and the section.

How to answer: per batch, in any form — `B3: accept all`, or `Q5 keep, Q8 off, Q10 no, …`. Each
answer becomes a **decision record D** (`status: agreed`), the Q is closed pointing at it
(`decides: "closed — D… (owner answer)"`), and the spec section is folded in the same change
(the path Q125/Q126 took). Where you say nothing, the shipped default stands.

`today` = what the implementation or spec does now (verified in the tree where stated);
`rec` = the recommended answer.

## Batch 1 — foundations, naming, scope (12)

- **Q1** — Captured binary or native implementation?
  rec: **native** — the product is native Rust; no captured binary ships.
- **Q3** — Which formats are in v0.1?
  today: adapters fish, zsh, bash, env, JSON, TOML, Nix (read-only). rec: **as shipped**.
- **Q4** — On-the-fly vs lazy capture of package descriptions?
  rec: **lazy, timestamped fetch** (D9: never a shipped corpus).
- **Q5** — Naming: `codex` is taken on crates.io, `openai/codex` exists; `codex-engine` is free.
  rec: **project/repo `codex-engine`, binary `codex`, crates `codex-*` unpublished**; settle the
  crates.io name before the first publish.
- **Q6** — Auto-generated `@desc` as default, or authored only?
  rec: **auto-generated default, authored overrides**.
- **Q7** — Agent write: confirmation each time, or a write-scoped grant enough?
  rec: **write-scoped grant** (grants + audit; confirm tokens for the high-risk classes).
- **Q8** — Reranker: on, off, optional? (1.1 GB)
  rec: **optional, off by default** (behind a flag).
- **Q9** — Journal pending writes for crash durability?
  rec: **yes** — an intent record before commit, resolved on next start.
- **Q10** — Expose `exec` at all in v1?
  rec: **no** — no raw exec surface in v1.
- **Q12** — TUI at v0.1 or REPL first?
  rec: **closed — both shipped**: REPL is the bare-`codex` default, the TUI is `codex tui` / `i`.
- **Q13** — Cap on `semantic_coverage` before recall answers "semantic not ready"?
  rec: **no hard cap — below half coverage hybrid degrades to lexical with `degraded: semantic`**.
- **Q14** — Does the daemon ever index `/etc` by default, or only on request?
  rec: **only on request**.

## Batch 2 — tiers, shells, NL, toolchain policy (12)

- **Q16** — Which shell-compatibility level is the v1 promise?
  rec: **fish, zsh, bash, and POSIX sh (`dash`) via the bash adapter; csh/ksh/tcsh listed, not adapted**.
- **Q17** — Which tier is the default on a machine that could run either?
  rec: **`personal`**.
- **Q18** — Does `machine` mode ship in v1 or after `personal` is usable?
  rec: **after `personal` is usable** (not v1).
- **Q49** — Is `?` the only escape into the planner?
  rec: **yes**, for now.
- **Q54** — Does NL need a model at all?
  rec: **no** — the deterministic subset handles the intent grammar; a model is optional.
- **Q56** — When install is not permitted, does the plan stop or offer the nearest capability?
  rec: **offer the nearest capability, stop the install step, report both**.
- **Q57** — Is a small model ever required for the intent endpoint?
  rec: **no**.
- **Q58** — Should the baseline toolchain install itself on first run?
  rec: **no — report only; install on explicit `ensure`**.
- **Q59** — Which small model, if any, ships as the optional parser?
  rec: **none ships in the binary; the M3.5 roster picks the candidate (Qwen3.5-4B class)**.
- **Q60** — Are the extension families a fixed set?
  rec: **yes for v1**.
- **Q61** — Is the toolchain per workspace or per session?
  rec: **per workspace**.
- **Q84** — Is the intent plan literally a contract?
  rec: **yes** — the plan is the typed contract (envelope, steps, re-validation).

## Batch 3 — the TUI: keys, panes, bars, pointer, motion (15)

- **Q19** — Which pane-focus keys can be promised across terminals?
  today: the `codex` preset (Ctrl+F find · Ctrl+Tab next · Alt+hjkl focus · Alt+Shift+hjkl resize ·
  Alt+z zoom · Ctrl+Space recall · Ctrl+Shift+P palette · Ctrl+Shift+J jobs) + `tmux` and `zellij`
  presets. rec: **confirm the three presets; document the per-terminal caveats**.
- **Q20** — Which tools are hosted as programs and which get native panes?
  rec: **interactive programs hosted in relay panes; graph/planes/sessions/jobs/metrics native**.
- **Q21** — Are micro-panes on by default?
  rec: **on when the pane has room; off below 80 columns**.
- **Q22** — What fits in the default bars at 80 columns?
  rec: **priority order as shipped — `state`, `loc`, `dir`, `clock`; the rest drop by priority**.
- **Q23** — How much scrollback does a relay pane keep?
  rec: **a 10,000-line ring per relay pane**.
- **Q24** — Graphics protocols (sixel, kitty, iTerm) in relay, or only in handover?
  rec: **handover only**.
- **Q33** — Is the echo on by default, and in which form?
  rec: **on, single-line**.
- **Q34** — Which glyph tier is the default on a terminal that declares nothing?
  today: `unicode` (app default). rec: **confirm `unicode`** (`ascii` only when the theme says so).
- **Q39** — Is the pointer on by default?
  today: `auto`. rec: **auto — on when the terminal reports mouse support**.
- **Q40** — Is `depth.edge` (the soft shadow) on in the default theme?
  rec: **on in `full` motion, off in `reduced` / `none`**.
- **Q41** — Is the second view announced in C44 the natural-language view of the next round?
  rec: **defer** (not v1).
- **Q67** — Motion default?
  today: `full`. rec: **confirm `full`**.
- **Q69** — Should the status line animate when idle?
  rec: **no**.
- **Q88** — How many candidates in the popup?
  rec: **8**.
- **Q89** — Does Enter accept ghost text?
  rec: **no — Tab accepts; Enter never** (R181).

## Batch 4 — themes, glyphs, fonts (6)

- **Q35** — Which six families are the default theme set?
  today: catppuccin-mocha, gruvbox-dark, nord, tokyo-night-night, rose-pine, solarized-dark.
  rec: **confirm these six**.
- **Q36** — May the program install fonts into the user's font directory?
  rec: **yes, with one explicit consent; never silently**.
- **Q37** — Does the `nerd` tier use the whole icon font or only the icons in the meaning table?
  rec: **only the icons in the meaning table**.
- **Q38** — Do gradients apply to text foregrounds (a wordmark, a title)?
  rec: **no for body text; allowed for a single title/wordmark**.
- **Q42** — Is the 25-theme list as shipped approved (including `tron-legacy`, CC BY-NC-SA)?
  rec: **approve the list; re-derive `tron-legacy` as a hand-tuned palette so no CC BY-NC-SA
  values ship** (keep the name + provenance note).
- **Q48** — Which theme when the terminal palette cannot be read?
  rec: **the `terminal` 16-colour theme**.

## Batch 5 — sessions, journal, retention, metrics (12)

- **Q25** — Where do session files live by default?
  rec: **under the state dir: `<state>/sessions/<id>.jsonl`**.
- **Q26** — Do agent steps capture full arguments and results by default?
  rec: **yes, through the redactor** (secrets scrubbed).
- **Q27** — What is the retention default?
  rec: **30 days or 200 sessions, whichever first**.
- **Q28** — One file per workspace session with user and agent steps interleaved, or per actor?
  rec: **one file per session, interleaved**.
- **Q29** — Compress archived sessions with zstd by default?
  rec: **yes**.
- **Q31** — Are session cards embedded into the recall index (semantic)?
  rec: **no by default** (opt-in).
- **Q32** — Are metric samples recorded in the session journal?
  rec: **no — live only**.
- **Q45** — Is a session `:let` recorded in the journal?
  rec: **yes, as a step**.
- **Q50** — What is the default "recent" window?
  rec: **7 days**.
- **Q52** — Is the agent's evidence page size 20 items?
  rec: **confirm 20**.
- **Q64** — Drain budget?
  rec: **10 s drain, then terminate**.
- **Q65** — Generation count kept?
  rec: **3**.

## Batch 6 — planes, env, consent, elevation (16)

- **Q43** — Which plane does the view open on?
  rec: **`user-shell`**.
- **Q44** — Does the multi-context view generalise to non-env settings, or is env the first instance?
  rec: **the model is generic (planes); env is the first instance**.
- **Q46** — May the view edit `user-login` (launchctl domain) without a per-write confirmation?
  rec: **no — confirmation required (or a grant)**.
- **Q47** — Is the `strings` scan for env names on by default?
  rec: **off; opt-in**.
- **Q51** — May the planner install a tool without a per-install confirmation?
  rec: **no — confirmation or a grant**.
- **Q53** — Are confirmed plans immutable (re-validated by CAS, never edited)?
  rec: **yes**.
- **Q55** — Is the dry-run text the undo journal's source?
  rec: **yes** — the staged plan is the journal's source.
- **Q63** — Default scope: user or system?
  rec: **user** (matches `daemon.mode` default `user`).
- **Q68** — Should the daemon segment show other users' jobs?
  rec: **no**.
- **Q96** — Is contextual elevation triggered by the session focus, by the argument kinds, or both?
  rec: **by the argument kinds**.
- **Q97** — Is a shadowing confirmation per session or persisted per user?
  rec: **per session**.
- **Q98** — Does a load-time ambiguity block the verb (hard error) or warn and defer to the call?
  rec: **warn and defer**.
- **Q99** — Is `@clear` allowed on a `pkg`/`job` call that needs `PATH`?
  rec: **no — refuse**.
- **Q100** — How does the runtime refuse? (the 2B never uses the error branch)
  rec: **structural refusal (capability/schema gate), never a model-emitted error**.
- **Q101** — Should the resolver refuse a low-confidence behaviour?
  rec: **no — return ranked candidates with confidence**.
- **Q102** — Is there a third, cross-program behaviour vocabulary above the `(name, label)` ops?
  rec: **no in v1**.

## Batch 7 — toolchain, dev, containers, seeds, types (16)

- **Q15** — How many components get an authored recipe in the seed, chosen by what?
  rec: **the curated seed set as shipped; grow by contribution**.
- **Q62** — When does `gc` remove an artifact?
  rec: **when unreferenced by any lock/workspace and older than the retention window; never a
  referenced one**.
- **Q70** — Is the default set installed whole on first query, or only the named tool?
  rec: **only the named tool (lazy)**.
- **Q71** — What is the threshold for "default" tools?
  rec: **the curated default tier, not a numeric cutoff**.
- **Q72** — Are languages tiered as in §12.3?
  rec: **yes**.
- **Q73** — Should `dev.files` views exist without their toolset?
  rec: **yes** — read-only views.
- **Q74** — Is container a root domain?
  rec: **closed — D99: yes as a graph domain; the CLI surface is `codex machine containers`**.
- **Q75** — Where do default toolsets live for seeding?
  rec: **in the repo `seeds/` as shipped**.
- **Q76** — Is Terraform default or optional?
  rec: **optional**.
- **Q77** — Embed mime-db and linguist, parse shared-mime-info at runtime?
  rec: **as shipped** (embedded tables + runtime parse).
- **Q78** — Is `type.<mime>` the join node to views and tools?
  rec: **yes**.
- **Q79** — Which popularity sources count?
  rec: **the shipped set as ingested in M8.0**.
- **Q80** — Are ranking weights fixed?
  rec: **fixed and versioned; no learning in v1**.
- **Q81** — Should Nix be installed by default?
  rec: **no — offered (R178), not installed**.
- **Q82** — Are catalogue dumps cached or shipped?
  rec: **cached, not shipped**.
- **Q83** — Do we parse NixOS option modules for config paths?
  rec: **yes — as shipped (SR-13)**.

## Batch 8 — network, contracts, taxonomy, scale (12)

- **Q66** — Is `SO_REUSEPORT` used?
  rec: **no** — a single socket owner.
- **Q85** — Who arbitrates conflicts?
  rec: **the daemon arbiter (leases, ORD-176)**.
- **Q86** — Does a running node get preempted?
  rec: **no preemption; leases expire**.
- **Q87** — Is `uncertain` distinct from `failed`?
  rec: **yes**.
- **Q90** — Are denied paths ever shown?
  rec: **no — the denial is shown, not the path**.
- **Q91** — Are `net.port.listen` results partial without root?
  rec: **yes, marked partial**.
- **Q92** — Is `net.addr.public` cached?
  rec: **yes, short TTL, marked cached**.
- **Q93** — Should Nix be the universal package substrate (nixpkgs base + native fallback)?
  rec: **yes** — as designed and shipped (SR-13, M8.0).
- **Q94** — What is the exact leaf list of the `sys` taxonomy?
  rec: **generated from the seed type universe, not hand-fixed**.
- **Q95** — Should `files("md")` sniff content types eagerly, or only when inconclusive?
  rec: **only when the extension is inconclusive**.
- **Q107** — How does the ledger scale at ≈ 94k options × ~4 predicates × tiers?
  rec: **derived and lazy; measure before scaling** (a spike, not a design change).
- **Q119** — How does a routine capture an arbitrary binary — recipe or generic proxy?
  rec: **generic proxy fallback, recipe override where one exists**.

## Batch 9 — spec-text repairs (5) — recommended: accept all

- **Q120** — §7.2 `?`: segment-optional and expression-optional share the token.
  rec: **amend §7.2** — `?` on a bare path binds to the last segment; an expression-level `?`
  needs a facet/action or parentheses; the canonical writer keeps that rule.
- **Q121** — `bin.rg.env~refresh` example vs the closed R285 action set.
  rec: **reword the example to a real action (`~verify`) — the closed set stands**.
- **Q122** — `E_CONFLICT_POST_COMMIT` named in §24.5 but absent from §17.3.
  rec: **reword §24.5 to `E_CONFLICT` + `overwritten_by_other:` (as M1 emits, D230)**.
- **Q123** — `shell.fish.config.paths` vs the adapter's `PATH`.
  rec: **canonical cell `PATH`; `paths` stays a CLI alias; amend the §24.1 examples**.
- **Q124** — `E_SHAPE` absent from the §17.3 table.
  rec: **add `E_SHAPE` to the table** (the implementation keeps it).
