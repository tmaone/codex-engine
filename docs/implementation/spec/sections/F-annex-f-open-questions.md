## Annex F — Open questions

> **In brief** — *Concept:* the open questions, Q1–Q94: each with the candidates considered and what would settle it · *Basis:* every round; the unresolved comments · *Stance:* an open question is written with its options, so answering it is a pick, not a debate · *Implementation:* Q41 (second configuration view) is the oldest open item in the UI area · *Edges:* the forced defaults in §1.11 are suggestions, not decisions

Each carries a default so the document is usable while the question is open. "Decides" is who can
close it.

| ID | Question | Default in v0.1 | Decides |
|---|---|---|---|
| Q1 | Captured binary or native implementation? (raised T3, never answered) | both, chosen per item (D6) | closed — D317 (triage) |
| Q2 | Is the invented surface acceptable, or should it stay path-only and embed an engine? | path + verbs; Rhai later (D2) | closed — the language is first-class (D23, §8) |
| Q3 | Which formats are in v0.1? (asked twice in T4, never answered) | wave 1: fish, JSON, TOML, plist (read), CSV (read), dotenv, INI; wave 2: zsh/bash, YAML (read) | closed — D317 (triage) |
| Q4 | On-the-fly vs lazy capture of package descriptions (his own hedge, T5) | two-stage; descriptions are an explicit fetch (D9) | closed — D317 (triage) |
| Q5 | Naming. `codex` is taken on crates.io (Typst's Unicode-notation crate) and `openai/codex` exists; `codex-engine` is free | working name `codex-engine`, no rename now; settle before any public release | closed — D317 (triage) |
| Q6 | Auto-generated `@desc` as default, or authored only? | generated, marked `@desc_origin = "generated"`, authored overrides | closed — D317 (triage) |
| Q7 | Does an agent write need confirmation each time, or is a write-scoped grant enough? | grant = write inside roots; confirm only outside roots / `--detach` | closed — D317 (triage) |
| Q8 | Reranker: on, off, or optional? (it costs 1.1 GB, V22) | optional, off by default, behind a flag and a measured gate | closed — D317 (triage) |
| Q9 | Journal pending writes for crash durability? | no journal in v1; flush on idle and on shutdown | closed — D317 (triage) |
| Q10 | Expose `exec` at all in v1? (widest surface) | yes, per-grant allowlist, argv only (D15) | closed — D317 (triage) |
| Q11 | Job body syntax | verb sequences, no control flow (D2) | closed — the language of §8 (D23) |
| Q12 | TUI at v0.1 or REPL first? | REPL/CLI first; TUI at M5 | closed — D317 (triage) |
| Q13 | What is the cap on `semantic_coverage` before recall answers "semantic not ready"? | 60% of tier-2 nodes, configurable | closed — D317 (triage) |
| Q14 | Does the daemon ever index `/etc` by default, or only on request? | read lazily, embed only on request (privacy of system config is lower, but volume is high) | closed — D317 (triage) |
| Q15 | How many components get an authored recipe in the seed, and chosen by what? | top ~150 by install popularity of the manager in use, plus every shell, editor and terminal multiplexer; the long tail is served by convention (§7.9) | closed — D323 (triage) |
| Q16 | Which shell-compatibility level is the v1 promise? | L1 (§8.7); L2 is a roadmap item, L3 is explicitly not promised | closed — D318 (triage) |
| Q17 | Which tier is the default on a machine that could run either? | `full` if the machine has ≥ 16 GB RAM and the model was already cached, else `lite`; always the user's explicit choice in `config.toml` | closed — D318 (triage) |
| Q18 | Does `machine` mode (§6.2) ship in v1 or after `personal` is usable? | `personal` first (it is the whole product for one user); `machine` mode's socket, worker and broker paths are built at M6 but not the default | closed — D318 (triage) |
| Q19 | Which pane-focus keys can be promised across terminals? Some terminals consume the chords before the program sees them: macOS Mission Control owns `Ctrl+arrows`, Terminal.app's Option is not Meta by default, kitty defaults `macos_option_as_alt = no`, VS Code catches `Ctrl+F`/`Ctrl+P` | `Alt+hjkl` is primary, `Ctrl+arrows` an alias delivered only when the probe sees it; a startup probe offers the `Ctrl+b` prefix preset when it does not; `Ctrl+g` lock is always available; a `tmux` preset ships for muscle memory | closed — D319 (triage) |
| Q20 | Which tools are hosted as programs and which get native panes? | host: interactive tools whose value *is* their UI (`lazygit`, `yazi`, `broot`, `htop`, `btop`, `ncdu`, `fresh`, `tig`, `gitui`, `hunk`); native: anything that is a projection of cells (listings, tables, diffs of pending writes, recall cards) | closed — D319 (triage) |
| Q21 | Are micro-panes on by default? | on, with three at most, never focused, dismiss-on-completion and a suppress list per rule (D34); if the first review round finds it noisy, switch to opt-in per rule family | closed — D319 (triage) |
| Q22 | What fits in the default bars at 80 columns? | top: cwd (truncated), git branch + dirt counters, time; bottom: state, jobs, load. Everything else is width-gated (§21.7) | closed — D319 (triage) |
| Q23 | How much scrollback does a relay pane keep? | 2,000 lines per pane by default (`--host-scrollback`), halved when more than four host panes are open; alt-screen programs have no scrollback by definition | closed — D319 (triage) |
| Q24 | Do graphics protocols (sixel, kitty, iTerm inline images) ever run in relay, or only in handover? | handover only in v1; the relay refuses and offers the handover — pass-through would need the emulator to own cell-cursor placement of graphics, which is the one thing a relay cannot fake | closed — D319 (triage) |
| Q25 | Where do session files live by default? | the user's state dir, date-partitioned; project-local `.codex/sessions/` only on request | closed — D321 (triage) |
| Q26 | Do agent steps capture full arguments and results by default? | full for the user's own sessions; for a third-party agent, `meta` unless its grant includes `sessions.read` | closed — D321 (triage) |
| Q27 | What is the retention default? | 90 days or 1 GB (whichever first) then compress; pinned sessions kept; `session gc` shows what would go | closed — D321 (triage) |
| Q28 | One file per workspace session with user and agent steps interleaved, or separate files per actor? | one file, steps carry the actor — the order *is* the record | closed — D321 (triage) |
| Q29 | Compress archived sessions with zstd by default? | no by default (grep-able); opt-in per config; compress on archive after retention age | closed — D321 (triage) |
| Q30 | Which border preset is the default? | `single` widgets, heavy focus, `double` for modals, `rounded` popups; ASCII profile maps to plain | closed — `rounded` is the default family (D55, C38); sharp families remain selectable |
| Q31 | Are session cards embedded into the recall index (semantic)? | no — sessions have their own card filter; embedding them into the machine index makes "find a config" ambiguous | closed — D321 (triage) |
| Q32 | Are metric samples recorded in the session journal? | no — rings are memory; a session records that a widget existed, not its samples | closed — D321 (triage) |
| Q33 | Is the echo on by default, and in which form? | on, `compact` | closed — D319 (triage) |
| Q34 | Which glyph tier is the default on a terminal that declares nothing? | `unicode`; `nerd` only after `:glyphs test` or an explicit setting | closed — D319 (triage) |
| Q35 | Which six families are the default theme set? | the research's six (Catppuccin, Tokyo Night, Gruvbox, One Dark, Nord, Solarized); the 60–70% claim is a planning assumption, not measured | closed — D320 (triage) |
| Q36 | May the program install fonts into the user's font directory? | on request only (`codex fonts install`), never silently; `uninstall` reverses it | closed — D320 (triage) |
| Q37 | Does the `nerd` tier use the whole icon font or only the icons in the meaning table? | only the table's icons (about 25 glyphs); the rest of the font is there but unused | closed — D320 (triage) |
| Q38 | Do gradients apply to text foregrounds (a wordmark, a title)? | no — chrome surfaces only; text stays one token | closed — D320 (triage) |
| Q39 | Is the pointer on by default? | yes on a TTY (`mouse = "auto"`), off on a non-TTY; `off` is one setting | closed — D319 (triage) |
| Q40 | Is `depth.edge` (the soft shadow) on in the default theme? | no; a theme may turn it on | closed — D319 (triage) |
| Q41 | Is the second view announced in C44 the natural-language view of the next round? | deferred: recorded, not invented | closed — D319 (triage) |
| Q42 | Is the 25-theme list as shipped approved (including `tron-legacy` with its CC BY-NC-SA provenance note)? | yes, pending review of the list | closed — D320 (triage) |
| Q43 | Which plane does the view open on? | `program` when it has entries, else `user-shell`; the sidebar remembers the last choice | closed — D322 (triage) |
| Q44 | Does the multi-context view generalise to non-env settings (switches, options), or is env the first instance? | the model generalises; the view ships env-only and grows a tab per domain later | closed — D322 (triage) |
| Q45 | Is a session `:let` recorded in the journal? | by name only (`:let FOO`), never the value | closed — D321 (triage) |
| Q46 | May the view edit `user-login` (launchctl domain) without a per-write confirmation? | no — consent per write; a "session-only" switch avoids it | closed — D322 (triage) |
| Q47 | Is the `strings` scan for env names on by default? | no, opt-in (it is noise, and it reads binaries) | closed — D322 (triage) |
| Q48 | Which theme when the terminal palette cannot be read? | `vesper` (top of the rubric), not a guess at the terminal | closed — D320 (triage) |
| Q49 | Is `?` the only escape into the planner? | yes: `?`, `:ask`, palette, `intent.plan`; a line that parses as grammar is never sent to NL | closed — D318 (triage) |
| Q50 | What is the default "recent" window? | 7 days, printed in the dry-run and one key to change | closed — D321 (triage) |
| Q51 | May the planner install a tool without a per-install confirmation? | no; the install is a step, always confirmed (or granted to the agent) | closed — D322 (triage) |
| Q52 | Is the agent's evidence page size 20 items? | yes, `intent.<id>.items(n, after)` | closed — D321 (triage) |
| Q53 | Are confirmed plans immutable (re-validated by CAS, never edited)? | yes; a changed graph makes the plan `stale` | closed — D322 (triage) |
| Q54 | Does NL need a model at all? | no for the enumeration/plan construction; a model parses the sentence when the grammar parser cannot | closed — D318 (triage) |
| Q55 | Is the dry-run text the undo journal's source? | yes, recorded at confirmation | closed — D322 (triage) |
| Q56 | When install is not permitted, does the plan stop or offer the nearest capability? | offers the nearest capability and reports `cannot` for the rest | closed — D318 (triage) |
| Q57 | Is a small model ever required for the intent endpoint? | no — optional 1.7B-class parser only, off by default | closed — D318 (triage) |
| Q58 | Should the baseline toolchain install itself on first run? | not silently: one consent for the curated set, or opt-in per tool | closed — D318 (triage) |
| Q59 | Which small model, if any, ships as the optional parser? | model-agnostic via llama.cpp with JSON schema; sized ≤ 2 GB; a 1.7B class measured adequate | closed — D318 (triage) |
| Q60 | Are the extension families a fixed set? | fixed shortlist (core, data, text, media, archive, net, sec, dev, docs, ai) + user-defined TOML | closed — D318 (triage) |
| Q61 | Is the toolchain per workspace or per session? | per workspace, `:toolchain use <id>` for a session override | closed — D318 (triage) |
| Q62 | When does `gc` remove an artifact? | when no enabled extension requires it and it has not been used for 30 days | closed — D323 (triage) |
| Q63 | Default scope: user or system? | user; `--system` opt-in | closed — D322 (triage) |
| Q64 | Drain budget? | 60 s default, per-job remaining known; defer if exceeded | closed — D321 (triage) |
| Q65 | Generation count kept? | two (current + previous); gc removes the third | closed — D321 (triage) |
| Q66 | Is `SO_REUSEPORT` used? | no: manager-owned socket or SCM_RIGHTS | closed — D324 (triage) |
| Q67 | Motion default? | `full`; `minimal` and `reduced` available; auto-reduced on dumb terminals | closed — D319 (triage) |
| Q68 | Should the daemon segment show other users' jobs? | only as `(n other)`/`busy` when they delay us | closed — D322 (triage) |
| Q69 | Should the status line animate when idle? | no | closed — D319 (triage) |
| Q70 | Is the default set installed whole on first query, or only the named tool? | whole set (consent shown), optionals never | closed — D323 (triage) |
| Q71 | What is the threshold for "default" tools? | CLI < 100 MB, permissive, no daemon/login | closed — D323 (triage) |
| Q72 | Are languages tiered as in §12.3? | core / preferred / optional as written | closed — D323 (triage) |
| Q73 | Should `dev.files` views exist without their toolset? | no: fs stays, view appears with the toolset | closed — D323 (triage) |
| Q74 | Is container a root domain? | yes | closed — D323 (triage) |
| Q75 | Where do default toolsets live for seeding? | TOML seeds per subdomain shipped with releases (§12.1) | closed — D323 (triage) |
| Q76 | Is Terraform default or optional? | optional; `tofu` is the default (BUSL-1.1 noted) | closed — D323 (triage) |
| Q77 | Embed mime-db and linguist, parse shared-mime-info at runtime? | yes (licence-driven) | closed — D323 (triage) |
| Q78 | Is `type.<mime>` the join node to views and tools? | yes | closed — D323 (triage) |
| Q79 | Which popularity sources count? | brew analytics, popcon, pkgstats, npm/pypi/crates downloads, stars; each with source and date | closed — D323 (triage) |
| Q80 | Are ranking weights fixed? | defaults as D106, tunable per capability | closed — D323 (triage) |
| Q81 | Should Nix be installed by default? | no — offered once, consented, reversible | closed — D323 (triage) |
| Q82 | Are catalogue dumps cached or shipped? | cached, evictable; only seeds ship | closed — D323 (triage) |
| Q83 | Do we parse NixOS option modules for config paths? | yes, lazily for the module in question | closed — D323 (triage) |
| Q84 | Is the intent plan literally a contract? | yes — one envelope | closed — D318 (triage) |
| Q85 | Who arbitrates conflicts? | only the daemon; leases on write sets | closed — D324 (triage) |
| Q86 | Does a running node get preempted? | no; drained; queued nodes may be preempted | closed — D324 (triage) |
| Q87 | Is `uncertain` distinct from `failed`? | yes | closed — D324 (triage) |
| Q88 | How many candidates in the popup? | ≤ 5 visible, counter shown | closed — D319 (triage) |
| Q89 | Does Enter accept ghost text? | no | closed — D319 (triage) |
| Q90 | Are denied paths ever shown? | no | closed — D324 (triage) |
| Q91 | Are `net.port.listen` results partial without root? | yes, marked partial | closed — D324 (triage) |
| Q92 | Is `net.addr.public` cached? | no — opt-in probe only | closed — D324 (triage) |
| Q93 | Should Nix be the universal package substrate (nixpkgs as the base catalogue and acquisition route, native managers as fallback) rather than harvesting each distribution's catalogue? | research deleg_5c74fba2; lands in §13.8 | the research comparison (coverage, cost, native-only remainder) | **answered 2026-12-22 — nix-primary with native fallback (D124)** |
| Q94 | What is the exact leaf list of the `sys` taxonomy (150–250 cells), with source, field, cost and permission per platform? | research deleg_c215abca (task 1); lands as Appendix L | the research outline, then a review pass | **answered — Annex L** |
| Q95 | Should `files("md")` sniff content types eagerly, or only when the extension is inconclusive? | open | closed — D324 (triage) |
| Q96 | Is contextual elevation triggered by the session focus, by the argument kinds, or both? | both, with focus first (listed) | closed — D322 (triage) |
| Q97 | Is a shadowing confirmation per session or persisted per user? | persisted per user in `lang.shadowing` | closed — D322 (triage) |
| Q98 | Does a load-time ambiguity block the verb (hard error) or warn and defer to the call? | open — v3.5 says the scan reports and the call still picks | closed — D322 (triage) |
| Q99 | Is `@clear` allowed on a `pkg`/`job` call that needs `PATH`? | open — `@clear` plus explicit `PATH` only | closed — D322 (triage) |
| Q100 | How does the runtime refuse? The 2B never uses the error branch (0/4 ambiguous, 16/17 unavailable answered with a call) | open — an explicit `abstain`/`confidence` field plus a candidate-set score threshold | closed — D322 (triage) |
| Q101 | Should the resolver refuse a low-confidence behaviour? | open — return it and let the caller decide (`score < 0.40` as caller policy) | closed — D322 (triage) |
| Q102 | Is there a third, cross-program behaviour vocabulary above the `(name, label)` operations? | open — no third layer yet; cross-program semantic search only | closed — D322 (triage) |
| Q103 | What is the lifecycle of a `proposed` subject — when does an unmapped external record become a real subject? | closed — proposed subjects are existent placeholders; promotion is never automatic; the rule is applicability (the claim applies to an existent real subject), batch approval (§28 §15) | closed — owner (2-R83) |
| Q104 | How does a query show the losing claims of a conflict? | closed — the accepted claim is the current resolution; conflicts are kept as fallback, ghosted in TUIs, shown on request (vocabulary current/fallback/complement/unsupported/proposed/superseded/unresolved; §28 §12) | closed — owner (2-R82) |
| Q105 | Is T7 text stored verbatim (licence permitting) or as a pointer with a local cache? | closed — pointer + cache; verbatim only where the licence permits and attribution travels; unstated = pointer only; texts are build-time assets (§28 §13, §35 §10) | closed — owner (2-R82/2-R83) |
| Q106 | Claim-id granularity: content-addressed or sequential with a source-local key? | closed — content-addressed ids stay (sha256 of subject, predicate, value_hash, source_hash), plus a short display id (base32 prefix of the hash, collision-checked); hashed intermediaries documented (§28 §15.9) | closed — owner (2-R83) |
| Q107 | How does the ledger scale at ≈ 94k options × ~4 predicates × tiers? | open — 2.6M claims today at 5 GB JSONL / 1.72 GB index; partition by source and tier | closed — D324 (triage) |
| Q108 | Do doc pages need an evidence pack (context plan), or is the man-page block sufficient? | closed — doc pages get an evidence pack (context plan `ctxplan-v1/doc.page`, prompt `P-doc-v1`; §26 §18); ablation queued on the GPU lease (A14) | closed — owner (2-R83) |
| Q109 | Is the exit-status semantics of a package manager curated (T5) or parsed from the docs store? | closed — both: curated and parsed from the docs store, part of the package-operation outcome contract with intermediate states and provenance (§34 §14) | closed — owner (2-R82) |
| Q110 | Does the ultra → 4B distillation corpus take only accepted rows (precision) or also ultra rows the 4B fails (recall)? | closed — accepted rows first (precision); failed rows kept beside it for a later recall pass (§28 §15.11; A6/P7) | closed — owner (2-R83) |
| Q119 | How does a routine capture an arbitrary binary — recipe or generic proxy? | recipe per binary; a generic `CommandProxy` with a parsed `--help`; both, proxy first | closed — D324 (triage) |
| Q120 | §7.2 `?`: segment-optional and expression-optional cannot be distinguished in canonical text (`foo.bar?`) — rule needed | rule: `?` on a bare path binds to the last segment; an expression-level `?` needs a facet/action or parentheses; the canonical writer keeps that rule | closed — D325 (triage) |
| Q121 | R285 closed action set vs §7.2 example `bin.rg.env~refresh` — missing action or illustrative example? | reword the example to a real action (`~verify`) — the closed set stands | closed — D325 (triage) |
| Q122 | `E_CONFLICT_POST_COMMIT` is named in §24.5 step 8 but is not in the §17.3 code table — add the code or reword §24.5? | reword §24.5 to `E_CONFLICT` + `overwritten_by_other:` (as M1 emits, D230) | closed — D325 (triage) |
| Q123 | §24.1 uses `shell.fish.config.paths` while the fish adapter's variable cell is `PATH` — what is the canonical shell.fish.config cell naming? | canonical cell `PATH`; `paths` stays a CLI alias; amend the §24.1 examples | closed — D325 (triage) |
| Q124 | `E_SHAPE` (length mismatch, §8.14/§8.7 list ops) is not in the §17.3 code catalogue — add the code or reword to `E_TYPE`/`E_VALIDATION`? | add `E_SHAPE` to the §17.3 table (the implementation keeps it) | closed — D325 (triage) |
