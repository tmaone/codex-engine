### M.5 Lens 1–4 finding index (all 62 findings)

Each row is a finding of the four lens reports; every one is absorbed in the chapter/section it
names and carried into the C87 items above (the class tags and the full diagnosis/evidence are in
`docs/1-specification/04-review/out/lens*.md`). `L1-*` map to C87-1…16, 19, 21–30; `L2-*` to C87-1, 3, 6, 7, 11,
13, 15, 18, 22–25, 31, 34–37; `L3-*` to C87-1–5, 9–14, 16, 19, 24, 27, 29–31; `L4-*` to C87-6–8,
17–20, 22–24, 28, 32, 33, 34, 36.

| ID | Class | Finding | Disposition |
|---|---|---|---|
| L1-1 | `[SOUNDNESS]` | [SOUNDNESS] `enum Value` omits first-class types and contradicts totality of equality/ordering | absorbed — see body amendments and C87 items |
| L1-2 | `[SOUNDNESS]`, `[PERFECTION]` | [SOUNDNESS] [PERFECTION] `CellPath` and `codex-lang` grammars (§7.2, §8.2) fail to parse the specification's own expressions and collide on `?` and `-` | absorbed — see body amendments and C87 items |
| L1-3 | `[SOUNDNESS]` | [SOUNDNESS] Postfix child-before-verb fallback (§8.4) causes silent data-dependent semantic hijacking | absorbed — see body amendments and C87 items |
| L1-4 | `[SOUNDNESS]`, `[BLINDSPOT]` | [SOUNDNESS] [BLINDSPOT] Write-gate durability contradiction, three-way rollback algebraic impossibility, and overlay phantom reads | absorbed — see body amendments and C87 items |
| L1-5 | `[SOUNDNESS]`, `[ELEVATION]` | [SOUNDNESS] [ELEVATION] Three drifting schemas for `Plan` (§15.5), `Contract` (§16.2), and `Chain` (§27.1), plus incompatible priority and error enums | absorbed — see body amendments and C87 items |
| L1-6 | `[SOUNDNESS]` | [SOUNDNESS] `PlanKey` omits execution context and temporal bucket, causing cross-grant cache poisoning and stale date plans | absorbed — see body amendments and C87 items |
| L1-7 | `[SOUNDNESS]`, `[ELEVATION]`, `[INTRA-LINK]` | [SOUNDNESS] [ELEVATION] [INTRA-LINK] Two unreconciled precedence models (`@layers` §7.8 vs `@planes` §10.1), non-linear poset misstated as a chain, and §9.6 contradiction | absorbed — see body amendments and C87 items |
| L1-8 | `[SOUNDNESS]`, `[INTRA-LINK]` | [SOUNDNESS] [INTRA-LINK] `sys` root-sovereignty conflict, three divergent `sys` path schemas, and `ip -j route` / NFR1 contradictions | absorbed — see body amendments and C87 items |
| L1-9 | `[SOUNDNESS]`, `[ELEVATION]` | [SOUNDNESS] [ELEVATION] Unreviewed §25 vs new §26: conflicting retrieval specs and mathematically impossible RRF score bands | absorbed — see body amendments and C87 items |
| L1-10 | `[SOUNDNESS]` | [SOUNDNESS] Crate workspace, binary count, config format, and state directory contradictions (§6.1/§6.3/§18.1 vs §29.1/§29.2) | absorbed — see body amendments and C87 items |
| L1-11 | `[BLINDSPOT]`, `[CROSS-LINK]` | [BLINDSPOT] [CROSS-LINK] Daemon upgrade-rollback trap on `state.db` schema migration, Linux `inotify` exhaustion, and `x86_64-darwin` support cliff | absorbed — see body amendments and C87 items |
| L1-12 | `[ENABLER]`, `[CROSS-LINK]` | [ENABLER] [CROSS-LINK] Static effect & read/write-set inference from typed `Contract` + Toolcards | absorbed — see body amendments and C87 items |
| L1-13 | `[SOUNDNESS]`, `[PERFECTION]`, `[ENABLER]` | [SOUNDNESS] [PERFECTION] [ENABLER] Ledger hygiene failures: `P1–P10` ID collision, duplicate `D108`, off-by-one R citations, unreviewed Annex J gaps, and Edition-1 cross-reference rot | absorbed — see body amendments and C87 items |
| L2-1 | `[SOUNDNESS]` | `[SOUNDNESS]` `flock` + `rename(2)` Inode-Replacement Race Clobbers Concurrent Writes | absorbed — see body amendments and C87 items |
| L2-2 | `[SOUNDNESS]` | `[SOUNDNESS]` Impossible POSIX Process Re-Attachment in PTY Handover + `SIGTTOU` / Async-Signal Safety Bugs | absorbed — see body amendments and C87 items |
| L2-3 | `[SOUNDNESS]` | `[SOUNDNESS]` Service Upgrade Handoff Deadlocks on `launchd` and Job Adoption Cannot `waitpid` Reparented Children | absorbed — see body amendments and C87 items |
| L2-4 | `[SOUNDNESS]` | `[SOUNDNESS]` `mv -n` Used as `dry_run` Mutates Disk, and Unexpanded `~` in Shell-Less `argv` Fails `ENOENT` | absorbed — see body amendments and C87 items |
| L2-5 | `[SOUNDNESS]` | `[SOUNDNESS]` `fchmod` After `system.posix_acl_access` Corrupts Linux ACLs; `fcopyfile` / `setxattr` Fail on Protected Kernel Xattrs | absorbed — see body amendments and C87 items |
| L2-6 | `[SOUNDNESS]` · `[INTRA-LINK]` | `[SOUNDNESS]` Seven Unreconciled Cross-Chapter Platform & Binary Contradictions | absorbed — see body amendments and C87 items |
| L2-7 | `[SOUNDNESS]` · `[BLINDSPOT]` | `[SOUNDNESS]` Path Containment TOCTOU, APFS Case/Unicode Aliasing, Firmlinks & Bind-Mount Lease Bypasses | absorbed — see body amendments and C87 items |
| L2-8 | `[BLINDSPOT]` · `[SOUNDNESS]` · `[CROSS-LINK]` | `[BLINDSPOT]` macOS TCC (Full Disk Access, Folder Privacy, Automation) Breaks the `LaunchAgent` Daemon Split-Brain | absorbed — see body amendments and C87 items |
| L2-9 | `[BLINDSPOT]` · `[SOUNDNESS]` | `[BLINDSPOT]` Linux Container/Cgroup Limits, Non-Systemd Environments, `nethogs` Privilege, and `sys` / Annex L Factual Errors | absorbed — see body amendments and C87 items |
| L2-10 | `[BLINDSPOT]` | `[BLINDSPOT]` System Sleep/Wake Clock Divergence and Read-Only Parent Directory / Orphaned Temp File Failure Regimes | absorbed — see body amendments and C87 items |
| L2-11 | `[SOUNDNESS]` · `[INTRA-LINK]` | `[SOUNDNESS]` Durability Inversion: `F_FULLFSYNC` on Best-Effort Journal vs. Plain `fsync` on Authoritative Write Gate | absorbed — see body amendments and C87 items |
| L2-12 | `[SOUNDNESS]` · `[ELEVATION]` | `[SOUNDNESS]` Linux `inotify` Watch-Limit Exhaustion, Non-Recursiveness & Atomic-Rename Watch Detachment | absorbed — see body amendments and C87 items |
| L2-13 | `[CROSS-LINK]` · `[INTRA-LINK]` | `[CROSS-LINK]` `cfprefsd` Stale-mtime Blind Spot, Exec-Time Stale Process Env, and `sys.net.ports` 4-Way Collision | absorbed — see body amendments and C87 items |
| L2-14 | `[ELEVATION]` · `[SOUNDNESS]` | `[ELEVATION]` Eliminate the `_codex` Multi-User Broker Daemon via Read-Only OS Page-Cache `mmap` Sharing | absorbed — see body amendments and C87 items |
| L2-15 | `[ELEVATION]` · `[CROSS-LINK]` | `[ELEVATION]` Separate the File Write Gate (§24) from an Imperative/API Mutation Gate for `container`, `defaults`, `launchctl`, `net`, and `pkg` | absorbed — see body amendments and C87 items |
| L2-16 | `[PERFECTION]` | `[PERFECTION]` Bare-Metal Hardening Details for `openat2`, `APFS` Space Accounting, and `defaults` Plist Typing | absorbed — see body amendments and C87 items |
| L2-17 | `[ENABLER]` · `[SOUNDNESS]` | `[ENABLER]` Kernel-Native Process-Tree Tracking (`kqueue EVFILT_PROC` + Linux Cgroups v2 / `pidfd_open`) Replaces Polling & Fixes Escaped-Child Cancellation | absorbed — see body amendments and C87 items |
| L2-18 | `[ENABLER]` | `[ENABLER]` Copy-on-Write Clones (`clonefile(2)` / `FICLONE`) for Instant, Zero-Byte Snapshots and Undo Staging | absorbed — see body amendments and C87 items |
| L3-1 | [SOUNDNESS] | [SOUNDNESS] `flock`-on-replaced-inode race, parent-path TOCTOU, and `E_VERIFY` clobber in the write gate | absorbed — see body amendments and C87 items |
| L3-2 | [SOUNDNESS] | [SOUNDNESS] Unconstrained `exec` `argv`/`stdin_path` and `fs.*` reads bypass grants, write gate, and `@secret` masking | absorbed — see body amendments and C87 items |
| L3-3 | [SOUNDNESS] | [SOUNDNESS] `own_writes` ordering contradiction, unbounded retention, and dirty-overlay read isolation hazards | absorbed — see body amendments and C87 items |
| L3-4 | [SOUNDNESS] | [SOUNDNESS] Path-prefix lease AB-BA deadlocks, TTL split-brain without fencing, and view/alias bypass | absorbed — see body amendments and C87 items |
| L3-5 | [SOUNDNESS] | [SOUNDNESS] Daemon upgrade `SCM_RIGHTS` fd leak on macOS, rollback socket loss, and unadoptable reparented child exit codes | absorbed — see body amendments and C87 items |
| L3-6 | [SOUNDNESS] | [SOUNDNESS] Index-time `--help` execution of untrusted `$PATH` binaries and span-slicing poisoning of `dry_run` | absorbed — see body amendments and C87 items |
| L3-7 | [SOUNDNESS] | [SOUNDNESS] PTY relay bidirectional deadlock, cancellation corruption, escape-sequence injection, and `auto`-handover escalation | absorbed — see body amendments and C87 items |
| L3-8 | [SOUNDNESS] | [SOUNDNESS] Secret leakage via unparsed chunks, unspecified `@secret` spawn injection, and unhardened state permissions | absorbed — see body amendments and C87 items |
| L3-9 | [SOUNDNESS] | [SOUNDNESS] `codex-elevated` root-helper attack surface and `confirm_token` multi-node contract gap | absorbed — see body amendments and C87 items |
| L3-10 | [SOUNDNESS] | [SOUNDNESS] Mutating or compacting mmapped vector sidecars causes Rust UB (`SIGBUS` / data race) | absorbed — see body amendments and C87 items |
| L3-11 | [ELEVATION] | [ELEVATION] Unify write serialization, leases, and containment into one `(DevIno)` Resource Coordinator + OS sandbox | absorbed — see body amendments and C87 items |
| L3-12 | [PERFECTION] | [PERFECTION] Explicit executor topology, cancellation-safe actors, and bounded backpressure channels for Annex I budgets | absorbed — see body amendments and C87 items |
| L3-13 | [INTRA-LINK] | [INTRA-LINK] Reconcile five internal contradictions across security, scheduling, journaling, and workspace layout | absorbed — see body amendments and C87 items |
| L3-14 | [CROSS-LINK] | [CROSS-LINK] `machine`-mode epoch split, `StreamHandle` leak vector, and `codex-lang` memory/fuel limits | absorbed — see body amendments and C87 items |
| L3-15 | [ENABLER] | [ENABLER] Unify `BLAKE3` into hash-chained logs, one universal `PlanDigest`, and `pidfd`/`audit_token_t` identity | absorbed — see body amendments and C87 items |
| L3-16 | [BLINDSPOT] | [BLINDSPOT] macOS APFS case/Unicode quirks, socket squatting, `flock` on NFS/FUSE, process-group escapes, and async-signal-unsafe handover restore | absorbed — see body amendments and C87 items |
| L4-1 | `[ELEVATION]` `[CROSS-LINK]` | [ELEVATION] Decouple the Specification into a Three-Ring Concentric Architecture (Kernel, Grounding, Workspace) | absorbed — see body amendments and C87 items |
| L4-2 | `[SOUNDNESS]` `[ELEVATION]` `[CROSS-LINK]` | [SOUNDNESS] Root Taxonomy Schism: `sys` Single-Root Mandate vs. 22 Scattered Peer Namespaces | absorbed — see body amendments and C87 items |
| L4-3 | `[ELEVATION]` `[INTRA-LINK]` `[CROSS-LINK]` | [ELEVATION] Unify Four Overlapping Layering, Plane, and Provenance Models | absorbed — see body amendments and C87 items |
| L4-4 | `[ELEVATION]` `[CROSS-LINK]` `[SOUNDNESS]` | [ELEVATION] Unify the Three Disconnected Execution Surfaces into One Contract IR and One MCP Surface | absorbed — see body amendments and C87 items |
| L4-5 | `[SOUNDNESS]` `[PERFECTION]` `[CROSS-LINK]` | [SOUNDNESS] Flagship Dry-Run Defect (`mv -n` Mutates Disk) and Missing Partial-Iteration Compensation Algebra | absorbed — see body amendments and C87 items |
| L4-6 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] Write-Gate Concurrency & Integrity Holes: `flock` Across `rename`, Overlay Poisoning, and Tool-Node Bypass | absorbed — see body amendments and C87 items |
| L4-7 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] POSIX `waitpid` Impossibility and PID Reuse Break Daemon Update Job Adoption | absorbed — see body amendments and C87 items |
| L4-8 | `[BLINDSPOT]` `[CROSS-LINK]` `[SOUNDNESS]` | [BLINDSPOT] Forward `state.db` Migrations Break Two-Generation Rollback, and `D118` Breaks `machine`-Mode Upgrades | absorbed — see body amendments and C87 items |
| L4-9 | `[SOUNDNESS]` `[INTRA-LINK]` `[PERFECTION]` | [SOUNDNESS] Retrieval & Model Stack Contradictions: Impossible RRF Score Bands, 12×–50× Rerank Budget Overflow, and Three Conflicting Tier Definitions | absorbed — see body amendments and C87 items |
| L4-10 | `[PERFECTION]` `[INTRA-LINK]` `[SOUNDNESS]` | [PERFECTION] `codex-lang` Lexical Scoping Poisoned by Implicit `ctx` Prefix Resolution, Grammar Gaps, and Unspecified Predicate Syntax | absorbed — see body amendments and C87 items |
| L4-11 | `[SOUNDNESS]` `[BLINDSPOT]` `[CROSS-LINK]` | [SOUNDNESS] Compound Security Gaps: Executing Untrusted Binaries at Index Time, Cross-User Leakage in Daemon Segment, and Env-Inheritance Contradiction | absorbed — see body amendments and C87 items |
| L4-12 | `[CROSS-LINK]` `[SOUNDNESS]` `[PERFECTION]` | [CROSS-LINK] Part II vs. Part IV Structural Drift: Divergent Crate Maps, Binary Topologies, and macOS State/Cache/Socket Paths | absorbed — see body amendments and C87 items |
| L4-13 | `[BLINDSPOT]` `[SOUNDNESS]` | [BLINDSPOT] Platform Traps Unaccounted For: macOS TCC/FDA Under `launchd`, APFS Case/NFD Collisions, and `inotify` Watch Exhaustion | absorbed — see body amendments and C87 items |
| L4-14 | `[PERFECTION]` `[INTRA-LINK]` | [PERFECTION] Resolve Edition 2.1 Accretion Artifacts: Contradictory Decisions, Reversed Facts, and Corrupted Cross-Reference Ranges | absorbed — see body amendments and C87 items |
| L4-15 | `[ELEVATION]` `[BLINDSPOT]` `[ENABLER]` | [ELEVATION] Add a First-Class Self-Observability Subtree (`eng.telemetry.*` / `sys.codex.*`) to Enforce the 64 NFR Budgets | absorbed — see body amendments and C87 items |
