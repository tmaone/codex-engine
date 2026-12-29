## Annex C — Non-functional requirements

> **In brief** — *Concept:* the non-functional requirements in prose: the qualities the system must have beyond function · *Basis:* probes from the research annexes; the numeric budgets live in §I · *Stance:* each NFR is measurable and cites the bench that would show it · *Implementation:* NFR1–NFR64, the newest from the grounding, plane, motion and contract rounds · *Edges:* this chapter has not been reviewed; its numbers are inherited from host measurements

Budgets are stated with the point at which they are measured, because a latency number without a
measurement point is decoration.

| ID | Requirement | Target | Measured at |
|---|---|---|---|
| NFR1 | Cold start | daemon: skeleton answering `resolve env.PATH` in ≤ 80 ms p50 · CLI one-shot `get env.PATH` ≤ 25 ms wall | process start → first response |
| NFR2 | Read latency | cached `@value` ≤ 1 ms p50 · first parse of a 50-line config ≤ 5 ms | inside daemon, after warm-up |
| NFR3 | Write latency | plan+validate ≤ 5 ms p99 · synchronous `committed` ≤ 50 ms p50 / ≤ 250 ms p99 · `accepted` ack ≤ 5 ms | ack = tool reply; commit = rename complete |
| NFR4 | Offline | every feature works with no network except explicit opt-ins: description fetch (D9), `ensure` installs (§15.4), `net.addr.public`/`net.probe` (§14.7), catalogue refresh (§13.9), model download (§29.2), `self-update` (§18.5) — all off by default in a sandboxed config | air-gapped run of the test suite |
| NFR5 | Footprint at idle | private RSS ≤ 60 MB (index pages mapped, not resident); no model session held when idle > 30 s | 5 min after last query |
| NFR6 | Disk | model ≤ 200 MB (jina code q ≈ 162 MB, V22); reranker optional and separate (≥ 1.1 GB); index ≤ 400 MB at 300k nodes (1-bit-only lite ≤ 165 MB; int8 rescore opt-in) | `du` of the cache dir |
| NFR7 | Privacy | no config value, env value or path leaves the machine unless the user enables the description fetch; secrets never enter the index, the audit log or a preview (V56, §19.5) | grep of index/audit artefacts for planted secrets |
| NFR8 | Portability | macOS arm64/x86_64, Linux x86_64/aarch64; one self-contained binary per platform linking only OS base libraries (macOS dynamic system libs are unavoidable; mirror `dlopen`-free builds where possible, replace `libudev` with pure-Rust netlink); optional `codex-elevated` helper; no Python/JVM/Node at runtime | CI matrix |
| NFR9 | Distribution | single binary; subcommands `daemon`, `mcp`, `tui`; no config file required to start | fresh-machine run |
| NFR10 | Safety | no write that corrupts a file, no write we could not parse, no blind overwrite, refusal instead of guessing | property tests P1–P5 (§J) |
| NFR11 | Bounded work | every enumeration has a depth and entry cap (default depth 6, 5,000 entries per directory) and reports truncation; no unbounded recursive scan of `$HOME` | code review + a synthetic 1M-entry tree |
| NFR12 | Determinism | same query + same epoch → same answer bytes; wildcard fan-out ordered by path; recall ordered by fused rank then path | repeat-run equality test |
| NFR13 | Endpoint-side composition (C5) | a value op over a 100k-item set costs no per-item round trip: filter/sort/take on 100k rows at the endpoint ≤ 100 ms p50, after one stream; pages of 500 | endpoint bench against a 100k listing |
| NFR14 | Lite model (C14) | `lite` tier RSS ≤ 300 MB and disk ≤ 300 MB; `full` tier is uncapped by policy but must still load lazily | RSS after first query, per tier |
| NFR15 | Session isolation (C4) | a session of uid A cannot read, list, recall or mutate any path of uid B: 0 leaks over the adversarial suite | test: two uids, planted file in B's home |
| NFR16 | Supported configurations | the matrix of §I.4 is what CI runs; a configuration not in the matrix is "works if it works", not supported | CI matrix |
| NFR17 | Workspace responsiveness (C18, C22) | input → echo ≤ 16 ms p95 while a host pane streams; full redraw of 200×50 ≤ 4 ms; idle: no frame loop, ≤ 1% CPU, tick wakes only | test rig with a synthetic 60 Hz pty producer | 
| NFR18 | Host pane overhead (C17) | keystroke → child write ≤ 2 ms p95; pty parse + render ≤ 8 ms p95 per frame; startup overhead over running the tool in a bare terminal ≤ 150 ms; emulator model ≤ 4 MB per pane at 2,000 lines of scrollback | bench, 80×24 and 200×50 panes |
| NFR19 | Bar budget (C20) | a bar refresh ≤ 2 ms p95 amortised, no segment blocks the UI thread > 50 ms; every segment's worst-case cost stated in its registry entry | bench at 1 s tick with the default segments, 10k-file repo |
| NFR20 | Find modal (C21) | keystroke → first results ≤ 30 ms p95 over 300k index entries; no typing stall on a cold index (results stream per section) | bench with the 300k fixture |
| NFR21 | Colour fidelity (C22) | every screen is usable with 16 colours (meaning never carried by colour alone); truecolor → 256 → 16 degradation is automatic | golden tests at the three depths |
| NFR22 | Restore after handover (C17) | the terminal is left in a valid state after any exit path: normal exit, child killed, our process panicked, our process received SIGTERM | scripted kill at each stage, then `stty sane` check and a fresh TUI start |
| NFR23 | Journal append (C24) | step → memory ≤ 200 µs p95; batch flush ≤ 250 ms after a step; no fsync on the interactive path except at commit and close | bench with a 1 kHz step generator |
| NFR24 | Journal crash (C25) | at most the last batch (≤ 250 ms of non-commit steps) lost; the readable prefix is always valid JSONL; recovery is deterministic | SIGKILL at random points; `session check` reports one truncation |
| NFR25 | Journal query (C26) | card read ≤ 1 ms per file; 10k cards filtered ≤ 100 ms warm; a 1k-step session loads ≤ 90 ms | fixture of 10k sessions |
| NFR26 | Journal size (C25) | card ≤ 8 KiB fixed; a 1k-step session ≤ 1 MB of JSONL typical | size of the fixture sessions |
| NFR27 | Metric sampling (C32) | ≤ 1% CPU at 1 Hz for the default set; zero samples when no widget or segment reads the series | idle vs widget-open measurement |
| NFR28 | Bars after C28 | bar redraw with the new segments stays ≤ 2 ms p95 amortised (extends NFR19) | bench with the default layout |
| NFR29 | Session memory (C24) | a closed session is evicted by LRU; working set capped at 200 MB by default | 10 sessions loaded, then a new query |
| NFR30 | Depth compositing (C33) | with a scrim and gradients on, a 200×60 truecolour frame stays ≤ 4 ms p95; gradient ramps recomputed on resize/theme change, not per frame | frame-time bench, full screen |
| NFR31 | Pointer (C36) | hit-test ≤ 50 µs over the hit list; a click's focus change is visible in the next frame; never enables `?1003h` any-motion reporting | input bench + escape-sequence capture |
| NFR32 | Fonts (C39) | embedded font payload ≤ 16 MB compressed; no font bytes are written unless `fonts install` runs; tier resolution ≤ 5 ms at startup | binary size check; strace-style write audit |
| NFR33 | Theme query (C36, C40) | the OSC 4/10/11 probe is non-blocking with a ≤ 150 ms fence, skipped on a non-TTY; the UI never waits on it to draw | startup trace on kitty/iTerm2/tmux/Terminal.app |
| NFR34 | Plane view (C46) | opening the view with 200 variables ≤ 50 ms; resolving one variable's chain ≤ 1 ms; a staged edit reflected in the tree in the next frame | bench on a 200-var environment |
| NFR35 | Env discovery (C47) | card lookup ≤ 20 ms warm; no `strings` scan or man parse at startup; a `strings` scan is capped (default 32 MB) and opt-in | cold-start trace; card index benchmark |
| NFR36 | Env secrets (C44) | no secret value appears in the session journal, the audit log, the echo or any log line; reveal ≤ 10 s | grep of a session that used a secret; audit inspection |
| NFR37 | Env writes (C45) | `launchctl` is called only after explicit consent; no write ever targets `/etc`; a failed write leaves the previous value and says so | audit log review; fault injection |
| NFR38 | Intent planning (C50) | `intent.plan` for ≤ 10k enumerated items, without any model call, ≤ 500 ms p95; the model, if used, only parses text | bench on a 10k-file fixture |
| NFR39 | Intent evidence (C50e) | an agent-visible enumeration is ≤ 20 items and ≤ 4 KB by default, pageable via `intent.<id>.items`; no file contents in evidence | token count of a plan response |
| NFR40 | Intent verification (C50d) | count/predicate checks over the enumerated set ≤ 100 ms; a failing postcondition stops the DAG before the next step | bench with 10k items |
| NFR41 | Capability probe (C50c) | `command -v` + `--version` + `man -w` per candidate ≤ 100 ms; an on-demand runner is budgeted ≤ 2 s cold, else install | probe timing; runner measurement |
| NFR42 | Intent consent (C50d) | no `ensure` install and no destructive step without confirmation (a human or an agent grant); `stale` plans never run | audit log; fault injection |
| NFR43 | Toolchain (C51) | id resolution ≤ 5 ms; capability→providers lookup ≤ 20 ms warm | bench on a 100-capability registry |
| NFR44 | Grounding a tool (C52) | probe (version + `--help` + man + completions) ≤ 500 ms p95 per tool; asserting the card ≤ 50 ms; no network unless install | bench on 20 tools |
| NFR45 | First start (C52c) | system-layer probing runs in the background, ≤ 2 s for the baseline set, never blocks the prompt | startup trace |
| NFR46 | Optional model (C52d) | never on the startup path; ≤ 2 GB resident; only invoked when the grammar parser fails or a field is missing; the graph is correct without it | run with model disabled; schema validation |
| NFR47 | Service install/status (C53) | `codex service status` ≤ 200 ms (one manager query, cached); `install --print` ≤ 50 ms | bench |
| NFR48 | Daemon handoff (C53c) | drain ≤ 60 s default; ready ≤ 10 s; health ≤ 5 s; client reconnect ≤ 30 s; job output never lost (journal file) | fault injection at each step |
| NFR49 | Daemon segment (C54) | 4 Hz percent, 10 Hz spinner, 1 Hz wait; ≤ 1 redraw/frame diff; zero redraws when idle | frame counter; CPU sample |
| NFR50 | Motion (C55) | every animation completes within its token (≤ 600 ms); reduced mode produces identical information; no flash > 3 Hz | snapshot tests on a virtual clock |
| NFR51 | Rendering (C55) | a diff frame ≤ 4 KB; full repaint only on resize; governor degrades animation if frame budget > 16 ms | probe measurement (61 B one-cell diff) |
| NFR52 | Update safety (C53c) | no interrupted job, no lost staged plan, rollback ≤ 30 s | chaos test killing the new generation |
| NFR53 | Subdomain toolset (C56a) | a default toolset plan is produced ≤ 200 ms from the TOML seed; install commands shown with size before consent | seed parse + install dry-run timing |
| NFR54 | Dev detection (C56a) | OS baseline presence detected in ≤ 50 ms (`xcode-select -p`, `cc --version`, `dpkg -s`); cached per toolchain id | bench |
| NFR55 | Dev cells (C56c) | `dev.lang.<id>.version` ≤ 20 ms warm (cached from the tool card §11.4); `dev.files` views parse ≤ 100 ms per MB | bench |
| NFR56 | Toolset install (C56) | consent screen lists every package, size and licence; install is one job; timeout 600 s per tool | audit log |
| NFR57 | Type recognition (C58) | `type."<path>"` ≤ 5 ms warm, ≤ 30 ms cold (magic first 4 KB only); `lsregister -dump` parsed once per session (4.3 s), never per file | bench on 1,000 files |
| NFR58 | Seed size (C58) | compiled type seed ≤ 2 MB; catalogue schema + seeds ≤ 5 MB; full Homebrew/nixpkgs dumps live in cache, evictable | build artifact size |
| NFR59 | Catalogue refresh (C59) | per-manager refresh ≤ 60 s p95 (Homebrew formula.json 32.9 MB, nixpkgs sweep 15 s); background job, incremental | bench |
| NFR60 | Nix sweep (C60) | full meta sweep ≤ 30 s warm, ≤ 15 MB memory for the record dump; never on the prompt path | bench |
| NFR61 | Contract validation (C61) | schema validation ≤ 5 ms per 100 nodes; a contract is rejected before queueing if invalid | bench |
| NFR62 | Arbitration (C61b) | conflict check ≤ 1 ms per node against active write sets; queue position visible ≤ 100 ms | bench |
| NFR63 | Slot suggestion (C63) | candidate list for a slot ≤ 30 ms p95 from cache, ≤ 200 ms cold; popup ≤ 5 candidates | bench on 100k-entry fs fixture |
| NFR64 | Result delivery (C61) | streamed events at ≤ 10 Hz; full chain in the txn ≤ 1 MB; evidence ≤ 4 KB per node by default | bench |


| NFR65 [round 15] | Runtime memory tiers | soft targets: `slim` 400–700 MB, `standard` 2.0–2.5 GB, `max` 4–5 GB including a local LLM; aim, report, degrade in order, never a hard gate | resident-set sample after 5 min; `model.degraded` events |
| NFR66 [round 15] | Asset integrity | every asset verified by sha256 from a manifest before load; atomic store; licence recorded; no executable model formats; offline-first | manifest verification test + offline run |
| NFR67 [round 15] | Learning locality | learned data stays on the machine by default; export/import only on explicit action; no telemetry upload | egress audit; export test |
| NFR68 [round 15] | Deletion | user delete propagates to cases, preferences, recipes, embedding caches, shadow evals and adapters by the next compaction (≤ 24 h); a deletion receipt is recorded | planted-fact test across stores |
| NFR69 [round 15] | Learning budgets | learned store ≤ 150 MB per user by default; distillation runs only on the idle CPU budget; interactive latency unaffected | store size; idle-CPU tracer |
| NFR86 [v3.7] | Ledger validation | whole-ledger `validate`: 0 schema errors, `claim_id` recomputed == stored on every claim, every anchor sha-ok, 0 orphan claims; a re-run adds 0 | `claims/cli.py validate`; two idempotent re-runs |
| NFR87 [v3.7] | Ledger parity | every record of every store reconstructs from its claims with 0 mismatches (26,463 cards, 174,961 doc records, 3,210 services, 7,801 `/etc` entries, 3,874 packages, 712 capability pairs, 89 capabilities) | parity script over the stores |
| NFR88 [v3.7] | Ledger scale | 2,612,947 claims in ≈ 5 GB JSONL plus a 1.72 GB rebuildable SQLite index; a query by subject/predicate/tier/source reads through the index, never a file scan | ledger stats; timed queries |
| NFR89 [v3.7] | Produce cost | 4B cards at 106.4 s/card (3,539 eligible ≈ 104.6 h); the design is verified on the holdout before any long produce (D206) | the produce driver's per-card timing |
| NFR90 [v3.7] | Gate quality | mean sentence support ≥ 0.80 over sentences ≥ 0.6, 0 invented terms (G-L3), literal support (G-L7); the short-anchor rule only where the anchor is < 200 words | `lingual/gate.py` on the holdout suite |
| NFR91 [v3.7] | Census closure | a capability landscape is claimed only when universe, designed set, covered cells, residue, negatives, level census and field completeness are printed by code from the store | the landscape builder's census report |
| NFR92 [v3.7] | Surface proof | the probe fails the build if any class lacks a universe census, a coverage diff, its negative claims or a declared mode | `harvest/vm/surface_probe.py` verify step |
| NFR93 [v3.7] | VM verify | non-empty floors, superset of the container snapshot, structural checks, a 20-program spot re-read, root-only fields marked, leak check; any failure fails the build | `harvest/vm/verify.sh` |
