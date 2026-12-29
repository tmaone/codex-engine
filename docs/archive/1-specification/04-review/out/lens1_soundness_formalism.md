# Lens 1 — Formalist Soundness, Type Theory & Ledger Hygiene

## Verdict

- **Core types and grammars are internally inconsistent.** `enum Value` (§7.1) omits six first-class value types required by §7.11/§8 (`Size`, `Duration`, `Percent`, `Regex`, `Range`, `Closure`); §8.2's BNF cannot parse facets, per-segment `?`, `~` operators, `_` lambdas, `ps.("fish")` shorthand, or `agent:<id>` plane facets; and §8.4's dynamic child-before-verb lookup breaks referential transparency.
- **Write-gate and rollback algebra has three soundness bugs.** §24 In brief contradicts §24.2 on whether `ack` is durable; three-way rollback (§24.6, D122) specifies a two-input diff over a pre-commit snapshot while never snapshotting post-commit bytes and skips validation/locking (`steps 4–9`); and overlay reads across concurrent clients can leak uncommitted dirty writes that later fail `E_CONFLICT`.
- **Three core abstractions exist as unreconciled duplicates.** Execution plans exist in three incompatible schemas (`Plan` §15.5, `Contract` §16.2, `Chain` §27.1) with disjoint priority enums and error codes; precedence exists as two incompatible models (`@layers` total order §7.8 vs `@plane` partial order misstated as a linear chain §10.1); and retrieval is specified twice with conflicting chunk sizes, tier counts, and mathematically impossible RRF score bands (§25 vs §26).
- **The `sys` root taxonomy and workspace layout contradict the rest of the architecture.** §7.14 claims `sys` is the sole root while §7.5/D99/D117 keep sibling roots; §7.13, §7.14, and Annex L assign three different paths to the same leaves; eager `sys` snapshots contradict NFR1's 80 ms cold start; and §6.1 vs §29.1 disagree on almost every crate name, binary count, and state path.
- **Ledger hygiene fails P15.** Dozens of Edition-2 remapping bugs remain (broken `§X.Y–OLD.Z` ranges, un-remapped `§23.7` in Annex L, every `R` citation in §27.15 off by one, duplicate `D108`, `P1–P10` colliding across Principles and Test Invariants, and 27 requirements + 48 NFRs missing from Annex G.1).

---

## Findings

### L1-1 — [SOUNDNESS] `enum Value` omits first-class types and contradicts totality of equality/ordering
- **Class:** `[SOUNDNESS]`
- **Location:** §7.1, §7.11, §8.2, §8.3, §8.6, Annex A (`Value`), R31, R34
- **Diagnosis:** §7.11 and R34 mandate `Size`, `Duration`, `Percent`, `Regex`, and `Range` as first-class value types, and §8.3/R31 require `Closure` values (plus dates/time windows in §14.3/§27.3). None of these exist in `enum Value` (§7.1). Simultaneously, Annex A asserts `Value` is pure serde-serialisable data with no graph identity, yet §7.1 includes session-bound handles `Opaque(OpaqueHandle)`, `Routine(RoutineRef)`, and `Stream(StreamId)`. Finally, §8.3 claims equality and comparison are both "total" and "type-strict" while returning `E_TYPE` for cross-dimension comparisons: a relation returning `E_TYPE` is partial, not total, and IEEE 754 `Float(f64)` has `NaN`, making total ordering undefined on `Value`. Dimensional units also lack canonical representation (`512kb` SI vs `2MiB` IEC, `1.5GB` fractional bytes, `40% + 10%` vs `100 * 40%`).
- **Proposal:**
  1. Split `Value` in `codex-proto` into pure `DataValue` (serde-serialisable) and runtime `EvalValue` (adding `Stream(StreamId)`, `Opaque(OpaqueHandle)`, `Routine(RoutineRef)`, `Closure(ClosureId)`).
  2. Add explicit variants to `DataValue`: `Size { bytes: i128, base: UnitBase }` (SI `1000` for `kb`/`MB`/`GB`, IEC `1024` for `KiB`/`MiB`/`GiB`), `Duration(i128)` (signed nanoseconds), `Percent(f64)` (or scaled `i64` basis-points), `Date(TimeWindow)`, `Regex { pattern: String, flags: RegexFlags }`, `Range { lo: i64, hi: i64, inclusive: bool }`.
  3. Replace §8.3's "total" claim with an explicit partial relation: `PartialEq`/`TryOrd` defined per type (IEEE totalOrder or NaN-rejection for `Float`, structural equality for `List`/`Map`/`Table`, `E_TYPE` for cross-type/cross-dimension comparisons and for unorderable types `Regex`/`Closure`/`Stream`/`Opaque`).
- **Evidence:**
  - §7.1: `enum Value { Null, Bool(bool), Int(i64), Float(f64), Str(String), Bytes(Arc<[u8]>), Path(PathBuf), List(Vec<Value>), Map(IndexMap<String, Value>), Table(Table), Ref(CellPath), Opaque(OpaqueHandle), Routine(RoutineRef), Stream(StreamId), Error(NodeError), }`
  - §7.11: `Three things the note put first-class, and each is a value type rather than a library call: **Units.** Size (512kb, 2MiB, 1.5GB), Duration (250ms, 90s, 2h), Percent (40%). ... **Regex as a value.** A literal /pattern/flags ... has type Regex.`
  - §8.3: `Equality and comparison are total and type-strict; numeric comparison widens Int → Float; comparing different dimensions (a Size to a Str) is E_TYPE, not false.`

### L1-2 — [SOUNDNESS] [PERFECTION] `CellPath` and `codex-lang` grammars (§7.2, §8.2) fail to parse the specification's own expressions and collide on `?` and `-`
- **Class:** `[SOUNDNESS]`, `[PERFECTION]`
- **Location:** §7.2, §7.11, §7.12, §8.2, §8.4, §10.3, §10.5, §14.5, §15.1, §15.9, §21.3, §21.11, D3, D23, R39
- **Diagnosis:** Seven grammar defects make §7.2 and §8.2 unable to parse examples that appear normatively elsewhere in the spec:
  1. **Closed `domain` production:** §7.2 hardcodes 8 domains (`env|fs|bin|config|shell|pkg|fn|jobs`), excluding `comp`, `ctx`, `dev`, `container`, `net`, `sys`, `session`, `toolchain`, `capability`, `type`, `tool`, `intent`, `txn`, `chain`, `ops`, `lib`, and `ctx` aliases (§7.10), directly violating R39/§7.12 (extensible data-registered domains).
  2. **Stale D2 text in §7.2:** §7.2 still declares `where`, arithmetic, and variables "absent from v1 (D2)" and recommends embedding Rhai — contradicting D23, §7.11, and §8.
  3. **Missing productions in §8.2:** `@facet` is dropped from §8.2's `postfix`/`expr`; `?` optionality in §7.2 is attached to `expr` instead of per `segment` (so `shell.default?.config` fails); `~` action/operator syntax (`txn.<id>~undo`, `bin.rg.env~refresh`, `~=`, `!~`, `~"..."`) has no production; `ps.("fish").cpu` (§8.4) and `jobs.(wait)` (§21.11) have no `"." "(" args ")"` production; `_` placeholder lambdas (`files.where(_.size > 10MiB)`, §7.11) and `params`/`args` have no productions; `set` keyword exists in §7.2 (`mutation`) but is omitted in §8.2 (`assign`).
  4. **Colon in plane facets:** §10.3 allows `env.<NAME>@<plane>` with `agent:<id>` planes, but `:` is illegal in `ident` (§7.2), making `env.TMPDIR@agent:claude` unparseable.
  5. **Kebab-case vs subtraction ambiguity:** `ident` allows `-` (`(ALPHA|"_"){ALNUM|"_"|"-"}`), so `a-b` and `x-1` lex as single identifiers while `a - b` is subtraction — unspecified in §8.2/§8.3.
  6. **Three-way `?` prompt collision:** At the prompt, `?` is defined simultaneously as (a) help overlay (§21.3/§21.12), (b) NL intent prefix (`? move ...`, §15.1), and (c) optional segment suffix (§7.2).
- **Proposal:**
  1. Replace §7.2's hardcoded `domain` with `root := ident` resolved at bind time against the domain registry + `ctx.aliases` (§7.10); delete the stale D2/Rhai bullet in §7.2.
  2. Unify §7.2 and §8.2 into one authoritative EBNF in §8.2:
     - `segment := ( ident | string ) [ "?" ] | "[" ( "*" | expr | expr ".." expr ) "]" [ "?" ]`
     - `facet := "@" ( ident | string )` (allowing `env.TMPDIR@"agent:claude"` or extending facet segments to `ident [ ":" ident ]`)
     - `action := "~" ident [ "(" args ")" ]` (for `txn.<id>~undo`, `bin.rg.env~refresh`)
     - `postfix := primary { "." segment [ "(" args ")" ] | ".(" args ")" | facet | action | "[" expr "]" }`
     - `assign := [ "set" ] cellpath ( "=" | "+=" | "-=" ) expr`
     - Add binary `~=` / `!~`, unary/placeholder `_` (desugaring to `|_| ...` within call argument scope), and string escape rules (`{{`, `}}`, `\"`).
  3. Mandate whitespace around binary `-` (or disallow `-` in `ident` and require quoting for hyphenated segments, matching Rust/Python/JS) — Option A: require whitespace around binary `-` (Nushell/kebab-friendly); Option B: disallow `-` in `ident` except inside quoted segments and flag names (`--foo-bar`).
  4. Disambiguate `?` at the prompt: `?` followed by space (`? <text>`) enters NL intent; bare `?` + Enter or `F1` / `:help` opens the help overlay; trailing `?` inside a cellpath is optionality.
- **Evidence:**
  - §7.2: `domain := "env" | "fs" | "bin" | "config" | "shell" | "pkg" | "fn" | "jobs"` and `expr := cellpath { facet } [ "?" ]` and `Proposals, not grammar: a where clause, arithmetic, and variables are deliberately absent from v1 (D2). The moment a job body needs a loop, the answer is to embed Rhai (V25) rather than grow this grammar.`
  - §8.2: `postfix := primary { "." segment [ "(" args ")" ] | "[" expr "]" }`
  - §8.4: `ps.("fish").cpu is cpu(ps, "fish")`
  - §15.1: `? move my recent photos I have downloaded to my photos archive at the prompt`
  - §21.3: `| ? | prompt | help for where you are (§21.12) |`

### L1-3 — [SOUNDNESS] Postfix child-before-verb fallback (§8.4) causes silent data-dependent semantic hijacking
- **Class:** `[SOUNDNESS]`
- **Location:** §8.4, R32
- **Diagnosis:** §8.4 rule 1 specifies: *"After a `.` on a value (a `primary` that is not a domain), a segment first tries a child of that value; if there is none, it is an application: `v.name` ≡ `name(v)`."* Two defects follow:
  1. **Semantic hijack by runtime data:** If a script writes `cfg.sort` intending the verb `sort(cfg)` on a `Map`, any config file containing a key literally named `"sort"` (or `"filter"`, `"count"`, `"keys"`, `"take"`) silently turns a verb call into a map lookup without error. Because config files are external/untrusted data (§19.1), runtime data alters program control/semantics.
  2. **Domain-prefix contradiction:** Excluding primaries that start with a domain makes `config.app.items.sort` or `ps.sort.top` illegal if `ps` is a domain/alias, contradicting §8.4's own examples.
- **Proposal:**
  - **Option A (strict separation, recommended):** `.` ALWAYS means child/field access; `|>` (or `::` / `.verb()`) is verb application. Parentheses `v.name()` unambiguously mean verb application regardless of whether a child `name` exists (promote §8.4 rule 2 from optional disambiguator to the required form for postfix verbs, keeping bare `v.name` strictly for child lookup).
  - **Option B (static-type dispatch):** Allow bare `v.name` verb dispatch ONLY on non-associative types (`List`, `Table`, `Str`, `Int`, `Float`, `Size`, `Duration`, `Regex`) where arbitrary user keys cannot exist, and forbid bare verb fallback on `Map` / `Node` (requiring `v |> name` or `v.name()`).
- **Evidence:**
  - §8.4: `1. After a . on a value (a primary that is not a domain), a segment first tries a child of that value; if there is none, it is an application: v.name ≡ name(v) and v.name(args) ≡ name(v, args).`

### L1-4 — [SOUNDNESS] [BLINDSPOT] Write-gate durability contradiction, three-way rollback algebraic impossibility, and overlay phantom reads
- **Class:** `[SOUNDNESS]`, `[BLINDSPOT]`
- **Location:** §9.1, §9.2, §9.4, §22.10, §24 In brief, §24.2, §24.3, §24.5, §24.6, §24.7, R8, R9, R194, D4, D5, D20, D122
- **Diagnosis:** Four compounding defects in the write path:
  1. **Durability contradiction:** §24 In brief asserts `the ack means durable`, whereas §24.2 step 6 (`ack returns here` at overlay update, before disk commit), §24.7 (`status: "accepted"`), and R8 ("acknowledged before it is on disk") explicitly make the ack non-durable.
  2. **Three-way rollback is algebraically ill-specified and lacks its required ancestor bytes:** §24.6 (D122/R194) defines three-way rollback as *"the base is the snapshot, the current file is compared with it, and edits made by anyone else since our write are kept"*. A three-way merge requires three inputs `(ancestor, ours, theirs)`. To revert *our* write (`old_bytes` → `new_bytes`) while keeping subsequent third-party edits (`new_bytes` → `disk_now`), the common ancestor MUST be **`new_bytes` (post-commit)**, with `ours = old_bytes` (pre-commit snapshot) and `theirs = disk_now`. Using the pre-commit snapshot as the base yields only a 2-way diff that cannot separate our hunks from third-party hunks. Worse, §24.5 step 6 only snapshots pre-commit bytes (`old_hash`), never post-commit bytes (`new_hash`), so the ancestor does not exist on disk (even though §22.10 erroneously claims the snapshot store holds "file bytes before and after").
  3. **Skipped validation and locking in `rollback --file`:** §24.6 says `rollback --file path@hash` runs *"through steps 4–9"* of §24.5. Steps 4–9 begin at metadata copy — skipping step 1 (`flock`), step 2 (CAS hash check), step 3 (create temp file), AND all of §24.4 validation (`W1–W7`).
  4. **Overlay visibility and post-ack failure:** Under §6.2 + §9.2 rule 4, all clients of the same uid share one overlay and read from it before disk. If Client A's write is acked into the overlay (`status: "accepted"`), Client B (e.g. an agent) reads A's dirty value, acts on it, and then A's async commit fails `E_CONFLICT` or `E_VERIFY`, B has acted on phantom state. Furthermore, coalescing write B onto pending write A within 25 ms (§24.5) leaves B's `base_hash` undefined (disk `H0` vs overlay `H1`).
- **Proposal:**
  1. Amend §24 In brief: replace `the ack means durable` with `status: "committed" means durable; status: "accepted" means validated in overlay (bounded commit ≤ 250 ms)`. For agents/contracts, default to waiting for `committed` (already ≤ 1 s in §24.7).
  2. Fix three-way rollback (§24.5, §24.6, D122): in §24.5 step 6, snapshot BOTH `old_hash` and `new_hash` (content-addressed, deduplicated — usually already present as the next write's `old_hash`), and specify the 3-way merge inputs explicitly as `merge3(ancestor = new_bytes, ours = old_bytes, theirs = disk_now)`. Route the merged bytes through **full validation (`§24.4 W1–W7`)** and **§24.5 steps 1–9** (not `4–9`).
  3. Scope the overlay read-your-writes rule (§9.2 rule 4): either (a) isolate dirty overlay entries per writer until `committed` (or tag them `@dirty = true` so other clients/agents refuse to base CAS writes on un-committed overlay state), and (b) define explicit eviction + failure notification (`write.failed` subscription event + journal `error` step) if an async commit fails after `accepted`.
  4. Specify coalesced patch chaining: when write B queues behind pending write A for the same file, B is planned against A's `result_hash` (`H1`) and linked to A; if A aborts, B is re-planned once against `disk_now` or aborted with `E_CONFLICT`.
- **Evidence:**
  - §24 In brief: `Stance: no byte reaches disk unvalidated; a snapshot precedes every commit; the ack means durable`
  - §24.2: `6 overlay  value visible to reads immediately; state = Dirty  (ack returns here)`
  - §24.5: `6. Snapshot the pre-commit bytes to state/snapshots/<blake3>.zst`
  - §24.6: `rollback --file path@hash restores whole-file bytes from a snapshot, itself through steps 4–9 so that the restore is as safe as any other write. It is a three-way restore (v1.1, from C81): the base is the snapshot, the current file is compared with it, and edits made by anyone else since our write are kept`

### L1-5 — [SOUNDNESS] [ELEVATION] Three drifting schemas for `Plan` (§15.5), `Contract` (§16.2), and `Chain` (§27.1), plus incompatible priority and error enums
- **Class:** `[SOUNDNESS]`, `[ELEVATION]`
- **Location:** §15.5, §16.2, §16.3, §16.6, §16.9, §17.3, §23.1, §27.1, §27.6, §28.1, §28.3, D109, Q84, R111, R172, R173, R176, R211
- **Diagnosis:** D109 and Q84 state that the intent plan *is* literally a contract ("one envelope"). In practice, the spec defines three mutually incompatible record shapes, two disjoint priority enums, and two unmapped error taxonomies:
  1. **Envelope gaps:** §16.2 omits `anchor` (required by §15.5/§16.6/R111 for stale checks), `schedule` (referenced as an envelope field by §16.4/§28.4/R173), and `budget` (referenced by §23.4/§27.1/§28.3/R211).
  2. **Node field collision:** In §15.5, `op` is a domain verb (`enumerate|ensure|move|copy|transform|import|trash|verify|report|shell`); in §16.3, `op` is a control/node kind (`cell|tool|expr|contract|condition|iterate|parallel|sequence|wait|assert|report|ask`); in §27.1, `kind` holds `cell|tool|...` and `op` is separate, plus top-level `edges[]` duplicates per-node `depends_on[]`.
  3. **Untrusted `satisfiable` boolean:** §16.2 puts `satisfiable: bool` as a client claim that the daemon re-checks; this invites TOCTOU confusion between client-claimed and daemon-verified satisfiability.
  4. **Priority mismatch:** §16.2/§16.6 define 4 classes (`interactive | foreground | background | idle`), while §28.1 defines 3 different classes (`interactive | normal | maintenance`).
  5. **Error code fragmentation:** §17.3 omits 12 error codes used normatively elsewhere (`E_TYPE`, `E_REGEX_UNSUPPORTED`, `E_ARG_TYPE`, `E_NO_SUCH_SWITCH`, `E_NOT_ALLOWED`, `E_BUDGET`, `E_ANCHOR_GONE`, `E_ENCODING`, `E_UNSUPPORTED`, `E_TOO_MANY`, `E_LOCKED`, `E_UNAVAILABLE`), §23.1 writes `E_GRANT` instead of `E_GRANT_DENIED`, and §16.9's 9 contract error classes have no formal mapping to §17.3's `E_*` codes.
- **Proposal:**
  1. **Architectural elevation:** Unify `Plan`, `Contract`, and `Chain` into a single typed ADT `Contract<S>` in `codex-proto`, parameterised by compilation phase:
     - `Contract<Skeleton>`: nodes carry `SlotValue` (`Resolved | Literal | Ref | Unbound(Vec<Candidate>)`); cannot be sent with `mode: apply`.
     - `Contract<Resolved>`: every required slot is `Resolved | Literal | Ref` (making `satisfiable` a structural property — zero `Unbound` slots on reachable branches — rather than an untrusted boolean).
     - `Contract<Anchored>`: carries `anchor: GraphAnchor`, `budget: Budget`, `schedule: Option<Schedule>`, `priority: Priority`, and `idem_key`.
  2. Separate node `kind` (`cell | tool | expr | contract | condition | iterate | parallel | sequence | wait | assert | report | ask`) from semantic `capability` / `op` (e.g. `kind: "tool", capability: "move.files"`), and drop redundant `edges[]` in favour of `depends_on[]`.
  3. Unify priority into one 4-variant enum across §16.2, §16.6, and §28.1: `interactive > foreground > background > maintenance` (mapping §16's `idle` → `maintenance`, §28's `normal` → `foreground`).
  4. Consolidate all `E_*` codes into §17.3 with a total mapping function `ErrorCode → ContractErrorClass` (§16.9), replacing `E_GRANT` in §23.1 with `E_GRANT_DENIED`.
- **Evidence:**
  - §16.2: `priority | interactive (default) · foreground · background · idle`
  - §28.1: `every job carries a priority class: interactive (a person is waiting), normal (an agent or a saved chain), maintenance`
  - §15.5: `op (enumerate, ensure, move, copy, transform, import, trash, verify, report, shell)`
  - §16.3: `Node kind: cell, tool, expr, contract, condition, iterate, parallel, sequence, wait, assert, report, ask`
  - §27.1: `Chain := { id, skeleton?, params[], nodes[], edges[], postconditions[], rollback?, budget }`

### L1-6 — [SOUNDNESS] `PlanKey` omits execution context and temporal bucket, causing cross-grant cache poisoning and stale date plans
- **Class:** `[SOUNDNESS]`
- **Location:** §27.10, §27.15 (item 4), §9.2, R207, D132
- **Diagnosis:** §27.10 keys the plan cache on `(intent sentence normalised, graph epoch, card versions)` and §27.15 item 4 keys on `(intent, normalised slots, card versions) + graph anchor`. Two fatal flaws:
  1. **Context blindness (security & correctness):** Neither key includes `(uid, agent_id/grant_hash, ctx.cwd, ctx.aliases_hash, toolchain_id, env_plane_hash, local_date, timezone)`. A relative path or alias (`my photos archive`), a date selector (`recent`, `yesterday`), or an agent's root grants all change the valid plan for the exact same normalised sentence. Caching across agents or across midnight serves wrong dates or leaks plans referencing out-of-grant paths.
  2. **Global epoch thrash:** Because §9.2 bumps a single global `epoch` on every watcher event or dynamic cell update, keying on global `epoch` (§27.10) drives cache hit rate near zero. Conversely, using a scoped `GraphAnchor` without specifying directory-membership hashes misses newly created files matching an `enumerate` glob.
- **Proposal:** Define `PlanKey` formally as:
  ```
  PlanKey = (
    normalised_intent,
    normalised_slots,
    uid,
    grant_digest,
    cwd,
    aliases_digest,
    toolchain_id,
    card_versions: BTreeMap<ToolId, Version>,
    temporal_bucket: Option<(NaiveDate, Tz)>,   // present iff any date/relative-time slot exists
  )
  GraphAnchor = {
    read_cells: Vec<(CellPath, Blake3)>,
    enumerated_dirs: Vec<(PathBuf, DirListingHash)>,
  }
  ```
  Cache lookup matches `PlanKey`, then re-validates `GraphAnchor` (checking only touched cells and enumerated directory hashes, never the global `epoch`).
- **Evidence:**
  - §27.10: `a plan cache keys on (intent sentence normalised, graph epoch, card versions) so an identical request inside the same epoch returns the same plan without re-synthesis`
  - §27.15 item 4: `PlanKey for the plan cache — structural key (intent, normalised slots, card versions) + graph anchor; a cache hit is valid only when the anchor matches`

### L1-7 — [SOUNDNESS] [ELEVATION] [INTRA-LINK] Two unreconciled precedence models (`@layers` §7.8 vs `@planes` §10.1), non-linear poset misstated as a chain, and §9.6 contradiction
- **Class:** `[SOUNDNESS]`, `[ELEVATION]`, `[INTRA-LINK]`
- **Location:** §1.8 (Walk C), §7.8, §9.6, §10.1, §10.2, §10.3, §10.4, D24, D60, D61, D64, R35, R94, R95, R99
- **Diagnosis:**
  1. **Poset misstated as total order:** §10.1 declares a linear precedence chain `system → user-login → user-shell → program → daemon → agent | shell → session`, then immediately admits that `user-login` (launchd GUI domain) and `user-shell` are *"not ordered against each other"* — and `agent | shell` is a fork. A branching poset has no unique `@chain` list or unique `inherited` parent; the spec leaves `program`'s inheritance when `user-login` and `user-shell` disagree undefined.
  2. **Overlap with §7.8 `@layers`:** §7.8 defines a second precedence stack (`os_default < package < admin < user < env`, plus `declaration`) addressed via `@layer`/`@layers`. Both models claim `env.PATH` / `env.TMPDIR`: Walk C (§1.8) queries `env.TMPDIR@layers` to view *planes*, §7.8 uses `@layers` for `env.PATH`, and §10.3 uses `@chain` and `env.TMPDIR@user` — where `user` is not even a valid plane name under §10.1 (which split it into `user-login` and `user-shell`, D60)!
  3. **Direct contradiction with §9.6:** §9.6 forbids all writes to `env.*` (`E_NOT_WRITABLE`), contradicting §10.4 / D64 / R99, which explicitly support writes to `user-shell`, `user-login`, `program`, `daemon`, `agent`, and `session` planes.
  4. **List-valued env vars break replacement semantics:** §10.1 states *"A later plane's entry replaces an earlier one"*, which cannot model `PATH`/`MANPATH`/`XDG_DATA_DIRS` prepend/append composition without reducing the entire variable to an opaque `~ amended` string.
- **Proposal:**
  1. **Architectural elevation:** Unify §7.8 and §10.1 into a single **Configuration Provenance Poset** (`ProvenanceGraph`): every node's `@layers` returns the DAG projection relevant to its execution context (e.g. `context = gui` traverses `system → user-login → …`; `context = tty` traverses `system → user-shell → …`; `context = agent:<id>` traverses `… → daemon → agent:<id>`). Make `@chain` an alias for the linearized active path of `@layers` for a chosen target context, and retire bare `user` as a plane id (require `user-login` or `user-shell`, or define `user` explicitly as a UI group header per D60's reversal clause).
  2. Attach a **merge semilattice tag** per cell schema: `LastWins` (scalars), `ListPrepend` / `ListAppend` (colon-separated paths, adding state `+ prepended` / `+ appended`), `SetUnion` (`conf.d`), `Constrain` (`declaration`, e.g. `/etc/shells`).
  3. Update §9.6 to align with §10.4: bare `env.X = v` without a target plane fails with `E_AMBIGUOUS` naming the writable planes (`@session`, `@user-shell`, `@program`, `@user-login`), while `env.X@<plane> = v` dispatches to §10.4's write mechanism.
- **Evidence:**
  - §10.1: `Precedence, lowest first: system → user-login → user-shell → program → daemon → agent | shell → session. A later plane's entry replaces an earlier one. ... the launchd domain dictionary and the shell's environment are not the same plane and are not ordered against each other`
  - §10.3: `env.<NAME>@<plane> — the value at one plane (env.TMPDIR@user, env.TMPDIR@program).`
  - §9.6: `writes to env.* do not exist in v1. Setting an environment variable for a future process is a shell-config write; the spec refuses env.X = … with E_NOT_WRITABLE`

### L1-8 — [SOUNDNESS] [INTRA-LINK] `sys` root-sovereignty conflict, three divergent `sys` path schemas, and `ip -j route` / NFR1 contradictions
- **Class:** `[SOUNDNESS]`, `[INTRA-LINK]`
- **Location:** §7.5, §7.12, §7.13, §7.14, §12.7, §14.7, Annex B (R14, R185, R191, R198, R199, R201, R204), Annex C (NFR1), Annex E (D99, D117, D120, D126, D128, D129), Annex L (L.4, L.8)
- **Diagnosis:** Six internal inconsistencies surround `sys`:
  1. **Single root vs sibling roots:** §7.14 / R198 / R201 assert `sys` is *the* single root and all domains (`dev`, `container`, `net`) mount *under* `sys`, directly contradicting §7.5, §7.12, D99 (`container` is a root domain), and D117 (`net` is a root domain).
  2. **Three conflicting `sys` leaf schemas:**
     - §7.13: `sys.hw.cpu`, `sys.hw.mem`, `sys.hw.gpu`, `sys.volumes`, `sys.usb`, `sys.pci`, `sys.extensions`, `sys.nvram`, `sys.tz`.
     - §7.14: `sys.cpu`, `sys.memory`, `sys.gpu`, `sys.storage.volumes`, `sys.devices.usb`, `sys.devices.pci`, `sys.software`, `sys.locale` (and `sys.net.{interfaces, ports, routes, dns, neighbours}` colliding with §14.7's `net.{iface, port.listen, route.default, neigh}`).
     - Annex L.4: `sys.hardware.cpu`, `sys.hardware.memory`, `sys.identity.serial`, `sys.power.thermals`, `sys.software.fonts`, `sys.locale.time.tz`.
     - Annex L.8's mapping table is itself broken: it claims `sys.fonts` and `sys.time` are "unchanged" when L.4 puts them at `sys.software.fonts` and `sys.locale.time`, and maps `sys.identity.{hostname,model,serial,uuid,chassis}` to `sys.hostname, sys.serial, sys.chassis, sys.firmware, sys.board` (dropping `model` and `uuid`).
  3. **Extras field contradiction:** §7.14 rule 1 puts platform extras in a facet `@extra`; Annex L.8 rule 3 puts them in a sub-record `vendor`.
  4. **Eager init vs NFR1:** §7.14 / R199 / D128 populate static `sys` cells eagerly at first start, but macOS `system_profiler` calls in Annex L.3 sum to > 4.5 s (23.45 s with fonts), violating NFR1 (`≤ 80 ms` cold start) and R14 ("no file content is parsed, no package manager is spawned").
  5. **`ip -j route` contradiction:** §7.14 and D129 establish that `ip -j route` *does* exist, yet §14.7 and R185 still state `ip -j route does not exist`.
  6. **Draft corruption in §7.14:** Tree contains `filevault/lecture` (typo for `filevault/luks`) and table contains `mmcli? — mokutil`.
- **Proposal:**
  1. Define the formal root homomorphism: `sys` is the conceptual machine root, and registered root domains (`fs`, `env`, `bin`, `config`, `shell`, `pkg`, `comp`, `ctx`, `fn`, `jobs`, `dev`, `container`, `net`) are top-level aliases mounted at `/` alongside `sys` (never duplicated under `sys.net.*` except `sys.net.ports` hardware inventory per Annex L.8 rule 6). Delete the duplicate `sys.net.{interfaces, routes, dns, wifi, proxy, firewall, neighbours, dhcp}` leaves from §7.14's tree.
  2. Delete §7.13's superseded path table (retain only `config.defaults` and the `system_profiler` measurement notes, folded into §7.14) and publish **one** canonical ID table reconciling §7.14 and Annex L.8 (fixing `sys.software.fonts` → `sys.fonts`, `sys.locale.time` → `sys.time` or `sys.locale.tz`, preserving `sys.identity.model`/`uuid`, standardising on `@extra` facet everywhere).
  3. Clarify D128/R199: the static `sys` snapshot pass runs as an **asynchronous background init job** started immediately *after* the socket binds (preserving NFR1 ≤ 80 ms); reads arriving before completion either wait on that single cell's resolver or return cached/on-demand results.
  4. Update §14.7 and R185 to use `ip -j route` with text fallback, and fix `filevault/lecture` → `filevault/luks` and `mmcli? — mokutil` → `mokutil` in §7.14.
- **Evidence:**
  - §7.14: `Extensions attach below, never beside. A new domain (dev, container, net) or a plugin's cells mount under a sys branch` / `filevault/lecture` / `mmcli? — mokutil`
  - §14.7: `ip route (text — ip -j route does not exist; only ip -j addr|link|neigh are JSON)`
  - Annex L.8: `sys.identity.{hostname,model,serial,uuid,chassis} → sys.hostname, sys.serial, sys.chassis, sys.firmware, sys.board` / `sys.displays, sys.fonts, sys.locale, sys.time, ... unchanged`

### L1-9 — [SOUNDNESS] [ELEVATION] Unreviewed §25 vs new §26: conflicting retrieval specs and mathematically impossible RRF score bands
- **Class:** `[SOUNDNESS]`, `[ELEVATION]`
- **Location:** §25.2, §25.5, §25.6, §25.8, §26.1, §26.3, §26.4, §26.8, §26.10, §26.13, Annex C (NFR6, NFR14), Annex E (D11, D27, D125, D130), Annex I (§I.2, §I.3, §I.5), R41, R196, R205
- **Diagnosis:** §25 (unreviewed from Edition 1) and §26 (new in Edition 2) specify the same recall pipeline with six direct contradictions:
  1. **Impossible RRF score bands (`[SOUNDNESS]`):** §26.13 / R205 / D130 define calibrated bands `strong ≥ 0.8`, `plausible 0.5–0.8`, `weak < 0.5`. Under §26.4's RRF formula `score(d) = Σ w_s / (60 + rank_s(d))` with weights `(1.0, 0.4, 0.8)`, the theoretical maximum score (rank 1 in all three lists) is `2.2 / 61 = 0.0361`! No document can ever score `≥ 0.5` or `≥ 0.8` unless an explicit calibration map `f: RRF_score → [0, 1]` (or cross-encoder logit sigmoid) is specified.
  2. **Chunk sizes:** §25.2 specifies `512 tokens` (~40 lines); §26.3 specifies `64–128 tokens`.
  3. **Kind mixing:** §25.2 returns one fused list deduped by cell path/file; §26.1 forbids mixing kinds ("ranks within kind and returns kind-tagged cards; it never mixes a file with a package in one undifferentiated list").
  4. **Model tier contradiction:** §25.6 (original), §I.5, D11, D27, R41, NFR14 define **2 tiers** (`full` uncapped jina, `lite ≤ 300 MB` jina); §25.6 (v1.2 addendum), §26.8, D125, R196 define **3 tiers** (`minimal ≈ 200 MB`, `balanced ≈ 700 MB`, `generous ≈ 1.5 GB`).
  5. **Disk budget arithmetic violation:** NFR6 caps index disk at `≤ 250 MB at 300k nodes`, yet §25.5 + §I.3 sum to `28.8 MB (1-bit) + 230 MB (int8) + 60–120 MB (tantivy) + 15 MB (paths.dict) = 334–394 MB`.
  6. **Latency and eval mismatch:** §26.10 cites "the 50 ms target of §I", whereas §I.2 specifies `≤ 90 ms p50` / `≤ 200 ms p99` for hybrid recall; §25.8 specifies a 250-query set (`recall@10`, `+8 pts` gate) while §26.9–§26.10 specifies `200–500 queries per kind` (`Recall@5`, `nDCG@10`).
- **Proposal:**
  1. **Merge §25 and §26** into one authoritative Discovery & Retrieval chapter (retaining §25's card schema, sidecar binary format, and `pkg.describe` fetch rules, and adopting §26's 3-tier model stack, per-kind ranking, and build-time classifier). Mark D27/R41/§I.5 superseded by D125/R196.
  2. **Fix score calibration (§26.13):** Specify that raw RRF scores are mapped to `[0, 1]` via `s_norm = rrf(d) / rrf_max` followed by isotonic/Platt calibration fitted on the eval set (or cross-encoder probability `σ(logit)` when reranked), and calibrate the `0.8 / 0.5` thresholds on the mapped probability, not raw RRF.
  3. **Reconcile NFR6 and §I.2:** Either raise NFR6 index cap to `≤ 400 MB` (with int8 rescore) or make 1-bit-only the default (`≤ 165 MB` total) with int8 rescore opt-in; align §26.10's latency citation to §I.2 (`≤ 90 ms p50`).
- **Evidence:**
  - §26.4: `score(d) = Σ w_s / (k + rank_s(d)) with k = 60 (Cormack et al., 2009), weights per signal (lexical 1.0, fuzzy 0.4, dense 0.8 by default, tuned per kind).`
  - §26.13: `recall reports strong ≥ 0.8, plausible 0.5–0.8, weak < 0.5`
  - §25.2: `truncated to 512 tokens` vs §26.3: `cut at ~64–128 tokens`
  - §26.10: `the whole recall is under the 50 ms target of §I` vs §I.2: `recall hybrid (warm model) | ≤ 90 ms | ≤ 200 ms`

### L1-10 — [SOUNDNESS] Crate workspace, binary count, config format, and state directory contradictions (§6.1/§6.3/§18.1 vs §29.1/§29.2)
- **Class:** `[SOUNDNESS]`
- **Location:** §1.7, §6.1, §6.2, §6.3, §7.10, §8.7, §10.1, §10.4, §10.6, §18.1, §18.3, §22.3, §25.4, §29.1, §29.2, §29.3, §29.4, NFR9
- **Diagnosis:** Edition 2 added §29 without reconciling §6, §10, §18, §22, or NFR9, producing six conflicting implementation contracts:
  1. **Binaries:** NFR9 and §18.1 mandate a **single binary** (`codex` with subcommands `daemon`, `mcp`, `tui`, `service`, `ui`), with `codex-elevated` separate (§19.7). §29.1 defines **five binaries** including a typo `coded` (vs `codexd` in §6.2/§10.1/§29.3), and §8.7 adds a sixth (`codex-run`).
  2. **Crates:** §6.1 specifies 14 crates (`codex-proto`, `codex-formats`, `codex-write`, `codex-index`, `codex-pkg`, `codex-jobs`, `codex-recipe`, `codex-run`, `codex-daemon`, `codex-mcp`, `codex-cli`, plus `codex-lang`, `codex-graph`, `codex-tui`); §29.1 specifies 10 different crates (`codex-core`, `codex-fs`, `codex-recall`, `codex-ground`, `codex-contract`, `codex-journal`, `codex-ipc`, plus the 3 shared names). Only 3 of 21 crate names agree.
  3. **State/cache/runtime directories:** §6.3 separates `cache` (`~/.cache/codex` / `~/Library/Caches/codex` for models/index, matching §25.4) and `runtime` (`$XDG_RUNTIME_DIR/codex` / `$TMPDIR/codex`), and puts macOS `state` at `~/.local/state/codex`. §1.7, §18.3, and §29.2 move macOS `state` to `~/Library/Application Support/codex`, and §29.2 collapses `index/`, `models/`, `seeds/`, and `run/codexd.sock` all inside `state/`.
  4. **Journal path & extension:** §22.3 stores sessions at `~/.local/state/codex/sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` with one footer at close; §29.2 puts them at `journal/sessions/*.jsonl`, and §29.4 erroneously says `a digest footer per record`.
  5. **Config file format:** §6.3 and §7.10 name `~/.config/codex/config.toml`; §10.1, §10.4, and §10.6 name `~/.config/codex/config.yaml`.
  6. **macOS `sun_path` limit:** §18.3 warns against `$TMPDIR` on macOS for being long (contradicting §6.2/§6.3), yet §29.2's `~/Library/Application Support/codex/run/codexd.sock` consumes 58 bytes *before* `/Users/<username>` (78+ bytes against macOS's 104-byte `sun_path` cap).
- **Proposal:**
  1. Designate §6.1 + §6.3 as the single authoritative workspace/filesystem specification and update §29.1–§29.4 to match:
     - **Binaries:** `codex` (single multicall binary: `daemon`, `worker`, `tui`, `mcp`, `run`, `service`, …) + `codex-elevated` (small audited sudo helper). Delete `coded`, `codex-tui`, `codex-mcp`, `codex-run` as separate binaries.
     - **Crates:** Merge the two lists cleanly into one workspace manifest (`codex-proto`, `codex-lang`, `codex-graph`, `codex-formats`, `codex-write`, `codex-run`, `codex-pkg`, `codex-ground` [absorbing `codex-recipe`], `codex-index`, `codex-contract`, `codex-journal`, `codex-jobs`, `codex-ipc`, `codex-daemon`, `codex-mcp`, `codex-tui`, `codex-cli`).
     - **Paths:** Keep §6.3's XDG split (`config`, `cache` for evictable `index/`/`models/`/`catalogs/`, `state` for durable `state.db`/`snapshots/`/`sessions/YYYY/MM/DD/<hhmm>-<ulid>.session`/`audit.jsonl`, `runtime` for sockets/locks). On macOS, use `~/.local/state/codex` (consistent with `~/.config/codex` in §6.3) and place the short runtime socket at `/tmp/codex-<uid>/d.sock` (mode `0700` dir, `0600` socket — 24 bytes, immune to `sun_path` overflow).
     - **Config:** Standardise on `config.toml` everywhere (fix §10.1/§10.4/§10.6 `config.yaml` → `config.toml`). Fix §29.4 `footer per record` → `footer at session close`.
- **Evidence:**
  - §18.1: `The daemon and the CLI are one binary: codex daemon run is what the unit executes ... There is no separate "service binary" to keep in step with the client.`
  - §29.1: `coded | the daemon: graph, gate, scheduler, indexes, journals, broker`
  - §6.3: `config | ~/.config/codex | config.toml` vs §10.1: `~/.config/codex/config.yaml`
  - §29.4: `journals are JSONL with an 8 KiB preamble card and a digest footer per record`

### L1-11 — [BLINDSPOT] [CROSS-LINK] Daemon upgrade-rollback trap on `state.db` schema migration, Linux `inotify` exhaustion, and `x86_64-darwin` support cliff
- **Class:** `[BLINDSPOT]`, `[CROSS-LINK]`
- **Location:** §9.2, §9.3, §13.8, §17.4, §18.5, §29.2, Annex C (NFR4, NFR11), Annex E (D118), Annex I (§I.4)
- **Diagnosis:** Four unconsidered operational and cross-layer failure regimes:
  1. **Irreversible upgrade rollback (§18.5 + §29.2 + D118):** §18.5 step 1 runs `codex daemon check` on generation `N+1` *"to confirm it can open the store and migrate the schema"*. If `N+1` migrates `state.db` forward and then fails `/health` at step 4, rolling back to generation `N` leaves `N` unable to open the newer `state.db` schema — turning a recoverable update into a daemon brick.
  2. **Linux `inotify` watch-limit exhaustion (§9.3 vs NFR11):** §9.3 puts *"One watcher per mount root ... recursive, via the `notify` crate (9.0)"*. On Linux, recursive `inotify` over `$HOME` (containing `.git`, `node_modules`, `.cargo`, `.cache`) allocates one watch descriptor per subdirectory, hitting `ENOSPC` (`fs.inotify.max_user_watches`) and violating NFR11 ("no unbounded recursive scan of `$HOME`").
  3. **Global epoch breaks pagination (§9.2 vs §17.4):** Because §9.2 bumps a single global `epoch` on every watcher event anywhere, and §17.4 rejects any `children` cursor whose `epoch` moved (`E_STALE_CURSOR`), background file churn in an unrelated directory aborts pagination of large listings.
  4. **Stale support matrix & offline claim (§I.4 vs §13.8; NFR4):** §I.4 lists `macOS x86_64 + nix` as `supported`, directly contradicting §13.8's finding that nixpkgs 26.11 dropped Intel Macs (`x86_64-darwin` has only 71 attributes). Meanwhile NFR4 claims every feature works offline except D9's description fetch, omitting `ensure` installs (§15.4), `net.addr.public`/`net.probe` (§14.7), catalogue refreshes (§13.9), model downloads (§29.2), and `codex self-update` (§18.5).
- **Proposal:**
  1. **Upgrade safety:** Snapshot `state.db` (SQLite `VACUUM INTO state.db.pre-<ver>`) before migration in §18.5 step 1, AND enforce expand-and-contract (additive-only) migrations across adjacent generations `N` and `N+1`; restore the backup on step-4 rollback.
  2. **Bounded Linux watching:** Restrict recursive watchers in §9.3 to explicitly registered config/package roots (never `$HOME` recursively); for `fs.*`, watch only currently open/subscribed directories lazily (reference-counted by active panes/subscriptions), with fanotify/stat fallback when `ENOSPC` occurs.
  3. **Per-mount/per-subtree epochs:** Track `(mount_id, subtree_epoch)` (or directory mtime+hash) in `children` cursors so unrelated watcher events do not trigger `E_STALE_CURSOR`.
  4. **Ledger fixes:** Mark `macOS x86_64 + nix` as `degraded / brew-only` in §I.4 (citing §13.8), and amend NFR4 to enumerate all explicit opt-in network operations (D9 fetch, `ensure` install, catalogue refresh, model pull, `net.probe`/`addr.public`, `self-update`).
- **Evidence:**
  - §18.5: `start it once as codex daemon check to confirm it can open the store and migrate the schema.` ... `a failure rolls back to the previous generation and re-execs it.`
  - §9.3: `One watcher per mount root that has one (fs, config, env files, pkg metadata dirs), recursive, via the notify crate (9.0).`
  - §I.4: `| nix | supported (reference) | supported | supported (reference) | supported |` vs §13.8: `x86_64-darwin 71 — nixpkgs 26.11 dropped Intel Macs.`

### L1-12 — [ENABLER] [CROSS-LINK] Static effect & read/write-set inference from typed `Contract` + Toolcards
- **Class:** `[ENABLER]`, `[CROSS-LINK]`
- **Location:** §8.6, §11.4, §16.2, §27.5, §27.15 (items 4, 7, 10), §28.2, R207, R209, D131, D132
- **Diagnosis:** The specification pays the full cost of typed switch schemas (`ExistingPath`, `CreatablePath`, §8.6), grounded toolcards (§11.4), and typed contract nodes (§16.3), yet treats four downstream mechanisms as separate ad-hoc lookups: (a) `GraphAnchor` read sets for `PlanKey` (§27.15 item 4), (b) prefix write-set leases in the scheduler (§28.2), (c) declared-effect sets for "no undeclared effects" verification (§27.15 item 7 / R209), and (d) saga commutativity checks for parallel branches (§27.15 item 10).
- **Proposal:** Add one `effect: EffectSignature` field to toolcard option schemas (`read_path`, `write_path`, `create_path`, `delete_path`, `pkg_mutate`, `net_io`, `pure`) and define a single pure static analyser `derive_effects(&Contract<Resolved>) -> EffectSummary { reads: Vec<PathScope>, writes: Vec<PathPrefix>, creates: Vec<PathPrefix>, deletes: Vec<PathPrefix>, pure: bool }`. Feed its single output directly into:
  1. `GraphAnchor` construction (`reads` → anchor hashes),
  2. §28.2 lease acquisition (`writes ∪ creates ∪ deletes` → prefix leases) and parallel commutativity check (`writes(A) ∩ (reads(B) ∪ writes(B)) = ∅`),
  3. §15.5 risk-class computation (`read-only | reversible | destructive`), and
  4. R209 post-execution "no undeclared effects" audit (comparing observed filesystem/watcher deltas against `writes ∪ creates ∪ deletes`).
- **Evidence:**
  - §8.6: `ExistingPath{file|dir|any, follow?} | CreatablePath`
  - §27.15 item 7: `"no undeclared effects" is checked against the declared effect set (R211)`
  - §28.2: `Leases are per path prefix for directory operations (a rename of a directory leases its subtree), which is what makes parallel branches safe (§27.14).`

### L1-13 — [SOUNDNESS] [PERFECTION] [ENABLER] Ledger hygiene failures: `P1–P10` ID collision, duplicate `D108`, off-by-one R citations, unreviewed Annex J gaps, and Edition-1 cross-reference rot
- **Class:** `[SOUNDNESS]`, `[PERFECTION]`, `[ENABLER]`
- **Location:** §1.6, §1.9, §6.1, §12.7, §12.10, §13.1, §13.9, §14.6, §16.5, §16.7, §16.10, §21.8, §21.18.3, §22.7, §22.10, §24.2, §25.2, §26.12–§26.13, §27.14–§27.15, Annexes opener, Annex A, B, D, E, F, G, H, J, K, L, P15
- **Diagnosis:** Despite P15 ("The document is a contract too") and Annex K's claim of build-time numbering/table checks, the ledgers contain systematic structural defects:
  1. **ID namespace collision:** `P1–P10` denotes **both** Constitution Principles (§1.6, `P1–P15`) and Write-Path Property Tests (Annex J.1, `P1–P10`, cited as `P1–P3` in §6.1 and `P1–P6, P10` in Annex D M1).
  2. **Duplicate decision ID & contradictory requirements:** `D108` appears twice in Annex E (original "Determinate receipt" and revised v0.12 "upstream installer"); R171 still mandates Determinate while R178 mandates upstream NixOS. Similarly, R69 (`monochrome Unicode/ASCII only — no icon fonts`), R89/D58 (6 theme families / 9 variants), and §21.8 (`codex-dark`/`codex-light`/`tokyonight-night`) remain active alongside R86/D55 (`nerd` tier), R91/D59 (25 themes, `tokyo-night-night`, no `codex-*`), without supersession marks.
  3. **All R-citations in §27.15 are off by one** relative to Annex B (`R207`–`R212` shifted by +1 from actual `R206`–`R212`).
  4. **Out-of-order subsections:** `§26.13` appears before `§26.12`; `§27.15` appears before `§27.14`; Part IV commentary cites nonexistent `§28.5`.
  5. **Broken remapped ranges & stale Edition-1 structure:** §1.9 still prints Edition 1's 8-part / 31-chapter map; Annex L cites `§23.7` four times for `net.*` (now `§14.7`); 15+ range citations in Annex B, G, A, and K kept the old v1.2 chapter number on the right side of the en-dash (e.g. `§10.1–17.2`, `§14.2–23.3`); Annex G.1 omits `R186–R212`, `NFR17–NFR64`, and `D31–D132`; Annex G.2 cites nonexistent `R7`; Appendix H ends with `*End of v0.3...*`.
  6. **Unreviewed Annex J coverage gap:** Annex J defines zero test invariants for `codex-lang` (§8), planes (§10), contracts/leases (§16/§28), 3-way rollback (§24.6), multi-witness verification (§27.15), session torn-tail recovery (§22.5), or `sys` cross-platform parity (§7.14).
- **Proposal:**
  1. Rename Annex J.1 invariants from `P1–P10` to `INV1–INV10` (updating §6.1, NFR10, Annex D M1) and add `INV11–INV18` covering language determinism/step caps, plane precedence & secret exclusion, lease mutual exclusion, 3-way rollback preservation, multi-witness verification, session torn-tail recovery, `PlanKey` re-grounding, and `sys` cross-platform schema parity.
  2. Assign the revised Nix installer decision a new ID (`D133`, marking `D108` `superseded by D133` per Annex E's own rule); mark R69 superseded by R86, R89/D58 superseded by R91/D59, R171 superseded by R178, and Q2/Q11/Q30 closed/superseded in Annex F.
  3. Reorder `§26.12`/`§26.13` and `§27.14`/`§27.15`; apply every fix in the patch table below.
  4. **Enabler:** Extend Annex K's build-time check script into a formal **Spec Referential-Integrity Linter** that parses all headings (`§N.M`), ID tables (`P`, `R`, `NFR`, `D`, `Q`, `INV`), and backticked `E_*`/crate identifiers, failing CI on any dangling `§` reference, broken range (`§A.X–B.Y` where `A ≠ B`), duplicate ID, out-of-order heading, or unmapped requirement in Annex G.1.
- **Evidence:**
  - §1.6: `| P1 | Address, not procedure.` vs Annex J.1: `| P1 | A write whose value equals the current value produces a byte-identical file`
  - §27.15 item 1: `(adopted, R207)` vs Annex B: `R206 | The parser slices slot values from spans ... (§27.15 item 1)`
  - Annex E: `| D108 | Nix offered once as a consented, reversible install (Determinate receipt preferred)...` AND `| D108 | (revised v0.12) Nix offered once via the upstream installer...`
  - Annex L.4: `net.* stays owned by §23.7`

---

## Ledger & cross-reference patch list

| Slice | Location | Current | Correct |
|---|---|---|---|
| Part I | §1.9 (table) | 8-part Edition 1 map (`Part 0`–`Part VII`, chapters `1–31`) | 4-part Edition 2.1 map (`Part I` §1–§5, `Part II` §6–§19, `Part III` §20–§23, `Part IV` §24–§29, `Annexes A–L`) |
| Part I | §1.9 (Reading paths) | `Walk A (0.8)` | `Walk A (§1.8)` |
| Part I | §1.11 | `Annexes A–H and K` | `Annexes A–H, K and L` |
| Annex A | `Toolchain` row | `(§11.1–19.2)` | `(§11.1–§11.2)` |
| Annex A | `Domain` row | 10 domains (`env`..`jobs`) | 14 domains (`sys`, `env`, `fs`, `bin`, `config`, `shell`, `pkg`, `comp`, `ctx`, `fn`, `jobs`, `dev`, `container`, `net`) |
| Annex E | In brief | `decisions, D1–D117` | `decisions, D1–D133` |
| Annex E | Opening prose | `Status is pending for every row: none of these has been confirmed... v0.1 exists` | `Status reflects user review per round (pending / agreed / explained / reversed / superseded).` |
| Annex E | Second `D108` row | `D108 \| (revised v0.12) ...` | Renumber to `D133`; mark original `D108` status `superseded by D133` |
| Part II | §6.1 (`P1–P3`) | `round-trip property test (P1–P3)` | `round-trip property test (INV1–INV3, Annex J.1)` |
| Part II | §7.2 (prose) | `Proposals, not grammar: a where clause, arithmetic, and variables are deliberately absent from v1 (D2)... embed Rhai` | Delete (superseded by D23 / §7.11 / §8) |
| Part II | §7.14 (tree) | `filevault/lecture` | `filevault/luks` |
| Part II | §7.14 (table) | `mmcli? — mokutil` | `mokutil` |
| Part II | §10.1, §10.4, §10.6 | `~/.config/codex/config.yaml` | `~/.config/codex/config.toml` |
| Part II | §10.3 | `env.TMPDIR@user` | `env.TMPDIR@user-shell` |
| Part II | §12.7 | `through the write gate (§25.2)` | `through the write gate (§24.2)` |
| Part II | §12.10 | `§11.1–19.2` | `§11.1–§11.2` |
| Part II | §13.1 | `the refresh is a job (§22.9)` | `the refresh is a job (§28.1)` |
| Part II | §13.9 | `evictable like any other cache (§22.9)` | `evictable like any other cache (§6.3, §28.1)` |
| Part II | §14.6 | `(§11.2's grounding rules apply)` | `(§11.4–§11.5's grounding rules apply)` |
| Part II | §14.7 | ``ip route` (text — **`ip -j route` does not exist**; only `ip -j addr\|link\|neigh` are JSON)` | ``ip -j route` (JSON on current iproute2, text fallback on older releases; §7.14, D129)` |
| Part II | §16.5 | `this is the preview §14.6 shows` | `this is the preview §14.5 shows` |
| Part II | §16.7 | `becomes a job row (§22.9)` | `becomes a job row (§28.3–§28.4)` |
| Part II | §16.10 | `with evidence capped (§15.6)` | `with evidence capped (§15.8, NFR39)` |
| Part III | §21.8 | `codex-dark`, `codex-light`, `tokyonight-night` (9 variants) | Align to §21.18.3 25-theme curated set (`tokyo-night-night`, etc.) |
| Part III | §22.7 | `already the plan for fs search, §7.3` | `already the plan for fs search, §7.7` |
| Part III | §22.10 | `audit log (§24.6)` | `audit log (§19.6)` |
| Part III | §23.1 | `returns E_GRANT` | `returns E_GRANT_DENIED` |
| Part IV | Opener commentary | `27.14, 28.5 and 26.10` | `§27.14, §28.1–§28.4 and §26.10` (`§28.5` does not exist) |
| Part IV | §24 In brief | `the ack means durable` | `status: "committed" means durable; ack means validated in overlay` |
| Part IV | §24.2 step 5 | `see 11.4` | `see §24.4` |
| Part IV | §24.6 | `itself through steps 4–9` | `itself through §24.4 validation and §24.5 steps 1–9` |
| Part IV | §25.2 | `(sidecar, see 12.5)` | `(sidecar, see §25.5)` |
| Part IV | §26.10 | `under the 50 ms target of §I` | `under the 90 ms p50 target of §I.2` |
| Part IV | §26.12–§26.13 | `### 26.13` precedes `### 26.12` | Swap order (`26.12` then `26.13`) |
| Part IV | §27.14–§27.15 | `### 27.15` precedes `### 27.14` | Swap order (`27.14` then `27.15`) |
| Part IV | §27.14 | `is sketched in §12` | `is sketched in §27.10` |
| Part IV | §27.15 (items 1,2,4,6,7,9) | `R207, R208, R209, R210, R211, R212` | `R206, R212, R207, R208, R209, R210` (matching Annex B) |
| Part IV | §29.1 | `coded` (binary) | `codex` (single multicall binary, `codex daemon run`, per §18.1 / NFR9) |
| Part IV | §29.2 | `journal/sessions/*.jsonl` | `sessions/YYYY/MM/DD/<hhmm>-<ulid>.session` (per §22.3) |
| Part IV | §29.4 | `a digest footer per record` | `a digest footer at session close` (per §22.3) |
| Annexes | Opener | `A–K`, `D1–D125`, `Q1–Q93` | `A–L`, `D1–D133`, `Q1–Q94` |
| Annex B | In brief | `R1–R185` | `R1–R212` |
| Annex B | R57 | `(§22.1–16.2)` | `(§22.1–§22.2)` |
| Annex B | R69 | active requirement (`no icon fonts`) | Mark `superseded by R86 / D55` |
| Annex B | R76 | `(§21.16.1–15.16.2)` | `(§21.16.1–§21.16.2)` |
| Annex B | R89 | active requirement (`6 families, 9 variants`) | Mark `superseded by R91 / D59` |
| Annex B | R95 | `(§10.1–17.2)` | `(§10.1–§10.2)` |
| Annex B | R132 | `(§18.1–20.2)` | `(§18.1–§18.2)` |
| Annex B | R140 | `(§18.5–20.6)` | `(§18.5–§18.6)` |
| Annex B | R148 | `(§12.1–20.2)` | `(§12.1–§12.2)` |
| Annex B | R162 | `(§13.2–21.3)` | `(§13.2–§13.3)` |
| Annex B | R171 | `(Determinate receipt + uninstall)` | Mark `superseded by R178` (upstream NixOS/nix-installer) |
| Annex B | R179 | `(§14.2–23.3)` | `(§14.2–§14.3)` |
| Annex B | R185 | `Linux sources without JSON (ip route text, ...)` | `Linux sources without JSON (ss, nmcli; ip -j route JSON with text fallback)` |
| Annex B | R202 | `(§8 of Annex G)` | `(Annex G.4)` |
| Annex D | M1 | `P1–P6, P10 pass` | `INV1–INV6, INV10 pass` |
| Annex F | In brief | `Q1–Q92` | `Q1–Q94` |
| Annex F | Q2, Q11, Q30 | stale v0.1 defaults (`D2`, `single` border) | Mark Q2/Q11 `closed (D23, §8)` and Q30 `closed (D55, rounded)` |
| Annex G | G.1 ranges (13 rows) | `§8.1–10.4`, `§22.1–16.2`, `§22.3–16.4`, `§21.16.1–15.16.2`, `§21.13.2–15.13.3`, `§10.1–17.3`, `§11.1–19.2`, `§18.1–20.2`, `§12.1–20.2`, `§13.2–21.4`, `§16.1–22.2`, `§14.2–23.4`, `§14.5–23.6` | `§8.1–§8.4`, `§22.1–§22.2`, `§22.3–§22.4`, `§21.16.1–§21.16.2`, `§21.13.2–§21.13.3`, `§10.1–§10.3`, `§11.1–§11.2`, `§18.1–§18.2`, `§12.1–§12.2`, `§13.2–§13.4`, `§16.1–§16.2`, `§14.2–§14.4`, `§14.5–§14.6` |
| Annex G | G.1 completeness | Stops at `R185`, `NFR16`, `D30` | Add rows for `R186–R212`, `NFR17–NFR64`, and `D31–D133` |
| Annex G | G.2 (`T3`) | `R4, R5, R6, R7` | Remove nonexistent `R7` (or restore its definition in Annex B) |
| Annex G | G.3 | `§7.8–9.12` | `§7.8–§7.12` |
| Annex H | Footer | `*End of v0.3. Review comments... iteration 4.*` | Delete stale v0.3 footer |
| Annex I | §I.4 | `macOS x86_64 \| nix \| supported` | `macOS x86_64 \| nix \| degraded (nixpkgs 26.11 dropped x86_64-darwin; §13.8)` |
| Annex J | J.1 IDs | `P1`–`P10` | `INV1`–`INV10` (plus new `INV11`–`INV18`) |
| Annex K | Opening & table | `Annexes A–K`; `§14.1–23.6` | `Annexes A–L`; `§14.1–§14.6` |
| Annex L | L.4 (×2), L.7, L.8 rule 6 | `§23.7` | `§14.7` |
| Annex L | L.8 mapping | `sys.identity.{hostname,model,serial,uuid,chassis} → sys.hostname, sys.serial, sys.chassis, sys.firmware, sys.board`; `sys.fonts`, `sys.time` "unchanged" | Map `sys.identity.{hostname,model,serial,uuid,chassis}` → `sys.{hostname,model,serial,uuid,chassis}`; `sys.software.fonts` → `sys.fonts`; `sys.locale.time` → `sys.locale.tz` (and add `model`/`uuid` explicitly to §7.14) |
