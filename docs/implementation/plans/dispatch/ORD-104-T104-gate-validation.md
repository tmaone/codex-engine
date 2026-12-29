# ORD-104 — T104: `codex-write` gate — resolve → recognize → plan → validate (W1–W7), refusals, dry-run

status: queued for the development session · milestone: M1 · refs: M1-DoR D5 + T104; spec §24.2
steps 1–5 (synchronous, ≤ 5 ms for < 1 MB configs), §24.4 W1–W7, §24.8 refusal table, §17.3 codes,
§9.4 (E_CONFLICT re-plan)

## Goal
A new crate `codex-write` with the **planning half of the gate**: taking a target cell + `Op` +
value it resolves the target file (containment, W7, the §24.8 refusal table), picks the adapter
(fish / toml / json), parses, plans, validates (W1–W7 + the request-level W2 the adapters cannot
do), and returns a `WritePlan` plus its `--dry-run` rendering. **Nothing is written** — the commit
(lock, temp file, metadata, durability, snapshots) is T105. No CLI wiring yet (T107).

## Scope (allowed paths)
`crates/codex-write/**` (new workspace member, §29.1 name), root `Cargo.toml` / `Cargo.lock`, this
order file, one line in `plans/NEXT-STEPS.md`. `codex-formats` read-only (if a helper is missing,
say so in RESULT rather than editing it); `codex-proto` not in scope (everything needed is there:
`ErrorCode`, `ErrorPayload`, `CodexError::Coded`).

## What to build (M1-DoR D5)

- **Crate** `codex-write` (no `unsafe`; deps: `codex-proto`, `codex-formats`, `blake3`; anything
  else must be justified in RESULT).
- **`gate.rs` public API** (names indicative; keep it small and rustdoc'd):
  - `WriteTarget { file: PathBuf, cell: CellPath }`, `PlanOptions { root: PathBuf, break_link:
    bool, allow_outside_state: bool }` (root = the allowed tree for this target, e.g.
    `~/.config/fish`; tests pass a temp root).
  - `plan_write(target, op, value, &opts) -> Result<WritePlan, CodexError>` — **read-only**.
  - `WritePlan { file, adapter: &'static str, patch: Patch, old_bytes_hash: [u8; 32],
    new_bytes: Vec<u8>, new_bytes_hash: [u8; 32], warnings: Vec<Warning>, meta: FileMeta }`
    (or equivalent; `new_bytes` is the splice result that would be written).
  - `render_plan(&WritePlan) -> String` — text for `--dry-run`; `WritePlan::to_json()` — its JSON
    (shape below), both pinned by goldens.
- **Step 1 resolve + containment + W7**:
  - expand `~`, refuse `..` components and non-absolute paths; canonicalize via the parent (target
    may be a new file? no — M1 never creates files: a missing target is `E_NOT_FOUND`);
  - a symlink whose resolved target escapes `opts.root` → `E_UNSAFE_PATH` with `resolved target` and
    `root` in the message (V45); a symlink inside the root is followed and the **resolved** file is
    the target (record the in-root symlink rule);
  - `stat` (no follow beyond the canonical path): regular file only (else `E_UNSAFE_PATH`), `nlink
    > 1` → `E_UNSAFE_PATH` with hint `"nlink=N; replacing breaks the link; pass --break-link to
    proceed"` (proceed when `break_link = true`), read the bytes (cap → `E_TOO_LARGE` with cap +
    actual size).
  - **W7 lives here** (the adapters leave it to `codex-write` as recorded in T101):
    regular/device/fifo/socket/nlink checks as above.
- **§24.8 refusal table as pure, testable checks** — `Refusals::classify(path, &FileMeta, opts)
  -> Option<CodexError>` (plus the parse-level ones after `adapter.parse`):
  - `/nix/store` (resolved target or the path before the link) → `E_MANAGED`, hint "managed by
    home-manager: the value comes from <flake path>; edit the module, or `set --detach` to break
    the link" (V3);
  - macOS preferences domain (`~/Library/Preferences/*.plist` or a `find`-able `cfprefsd`-owned
    path) → `E_MANAGED`, hint `defaults write <domain> <key> -<type> <value>` (V34);
  - `/usr/bin/...`, `/System/...` (SIP) → `E_FORBIDDEN`, hint "protected by SIP; not writable even
    as root" (V35);
  - under `/etc`, `/Library`, `/usr/local/etc` and not ours → `E_NEEDS_ELEVATION`, hint = the exact
    `sudo codex-elevated set …` command line for this target/op/value (D17);
  - Homebrew keg file (`/opt/homebrew/Cellar/...`, `/opt/homebrew/opt/...`, or `@managed_by=brew`)
    → `E_MANAGED`, hint "package-owned; the owning config is <path>; this file will be replaced on
    upgrade";
  - owner `root` and mode `0444` (T0 file) → `E_NOT_WRITABLE` with owner/mode + elevation hint;
  - pre-existing parse error from `adapter.parse` → `E_PARSE` with its span + hint "refusing to
    edit a file that does not parse; quoting this range would lose text" (V56) — fish's tolerant-
    outer rule does not change this: a file the adapter refuses is refused;
  - no writable adapter (unknown extension/format — YAML, plist, CSV, `.env`) →
    `E_UNSUPPORTED_FORMAT` naming the format and its read-only status;
  - value fails the node's declared type → `E_VALIDATION` (request-level W2 below);
  - target cell `@secret` (a flag in `PlanOptions`/target, a stub in M1) → `E_SECRET_MASKED`
    "value is a credential; plaintext read/write requires an explicit `--reveal` in the TUI";
  - parent directory not writable → `E_DIR_NOT_WRITABLE` (real check on the directory mode/owner);
  - `E_BUSY` is T105's. `E_CONFLICT` is T105's.
  Make `FileMeta { mode: u32, uid: u32, nlink: u64, is_regular: bool }` injectable so unit tests
  can construct every row without root or special files; path classification is a pure function
  over `&str`/`&Path`.
- **Adapter choice**: a small registry (`FishAdapter`, `TomlAdapter`, `JsonAdapter`) — extension
  hint first (`.fish`, `.toml`, `.json`), then `sniff`; a tie needs Strong; no adapter →
  `E_UNSUPPORTED_FORMAT` naming the extension.
- **Step 4 plan**: `adapter.plan(doc, cell, op, value)` (`E_ANCHOR_GONE`, `E_UNSUPPORTED`,
  `E_NOT_FOUND`, `E_VALIDATION` surface as returned).
- **Step 5 validate**: splice `new = old[..start] + replacement + old[end..]` from a fresh
  `resolve_range(doc, anchor)`; `adapter.validate(old, new, patch)` (W1, W3, W4, W5, W6, type-strict
  read-back); then the **request-level W2 the adapters cannot do** (T101 note): parse `new` with
  the adapter and resolve `cell` → value **type-strict equal** to the requested value, else
  `E_VALIDATION`; then W7 re-check on `new`'s length (≤ cap) and the result hash == `blake3(new)`.
- **Dry-run text** (`render_plan`), pinned by a golden:
  ```
  dry-run: set shell.fish.config.paths on /Users/…/config.fish (fish)
    anchor: fish_set_values at line 8, col 1
    - set -gx PATH /usr/bin /bin /usr/sbin /sbin
    + set -gx PATH /usr/bin /bin /usr/sbin /sbin /opt/homebrew/bin
    warnings:
      - multi-writer: PATH is also written at line 5, col 1
    base blake3: <16 hex>  result blake3: <16 hex>  bytes 1234 -> 1256
    nothing written (dry-run)
  ```
  The `-`/`+` lines are the old line(s) overlapping the anchored range and the replacement spliced
  in (single-line statements show one `-`/`+` pair; multi-line show their lines).
- **JSON** (`to_json`) — sorted keys: `{status: "dry-run", cell, adapter, file, anchor: {kind,
  selector}, warnings: [{kind, message}], base_hash, result_hash, replacement, old_bytes,
  new_bytes}` with hashes full hex? pick (16-hex prefix like §17.3 display or full 64 — decide and
  pin).
- **Tests** (`crates/codex-write/tests/gate.rs` + unit tests):
  - happy path for fish (the golden `golden_config.fish` content copied into a temp root), toml
    and json; assert `plan_write` **does not modify the file** (bytes + mtime unchanged) and the
    rendered dry-run equals the golden; `to_json` golden;
  - every §24.8 row: pure path/meta classification (nix store, cfprefsd, SIP, /etc elevation hint
    containing `sudo codex-elevated set`, brew keg, root-0444, hardlink nlink=2 + `break_link =
    true`, outside-root symlink, `..`, unknown ext → `E_UNSUPPORTED_FORMAT`, unwritable dir);
  - W7 stat cases with real temp files (hardlink created with `std::fs::hard_link`, symlink to
    outside the temp root, fifo? skip if not portable — note);
  - request W2 type-strict (request `"4"` for an int cell → `E_VALIDATION`), pre-existing parse
    error → `E_PARSE` with span, over-cap file → `E_TOO_LARGE`, anchor gone after a hook (or by
    calling validate with a doctored patch) → `E_VALIDATION`/`E_ANCHOR_GONE` as the layers give it;
  - `E_NEEDS_ELEVATION` command-line rendering; `E_MANAGED` hints with the flake path / owning
    config.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green (283 prior tests unchanged); no `unsafe`; `python3 tools/docs/check.py` no new findings;
append `## ACK` / `## RESULT` (decisions: symlink-in-root rule, `FileMeta`/classifier shape, hash
display, dry-run format, JSON shape, `--break-link` semantics, what a "root" is in M1); commit +
push `main` (the researcher pushes if push is refused unattended).

Executor: the **development** session, working sequentially in the main checkout on branch `main`;
persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`.
Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped; repo
`main` at `ed00c07` (T103) — 283 tests green; `codex-formats` has `FishAdapter`, `TomlAdapter`,
`JsonAdapter`, the shared `validate`/`resolve` helpers and the CST-lite.

## ACK

Mode: **Principal Rust Architect**. ACK delivered 2026-12-29 by the development session.

- In scope: `crates/codex-write/**` (new workspace member), root `Cargo.toml` / `Cargo.lock`, this
  order file, one line in `plans/NEXT-STEPS.md`.
- Out of scope and untouched: `codex-formats` (read-only; no helper was missing),
  `codex-proto`, other crates, `docs/spec`, records, `data/`.
- New deps: `blake3 = "1.8"`, `serde_json = "1"` (the dry-run JSON; both already in the workspace
  lock, `serde_json` already a dependency of `codex-formats`); dev-dep `tempfile = "3"`. No
  `unsafe`.

## RESULT

Mode: **Principal Rust Architect**. New crate `codex-write` (`src/{lib,gate,meta,refusals,render,select}.rs`),
`tests/gate.rs` (23 tests) plus 10 unit tests and `tests/fixtures/golden_config.fish` (a copy of
the fish golden). **316 tests green** (283 prior unchanged + 33 new); fmt/clippy clean; no
`unsafe`; `codex-proto` and `codex-formats` untouched.

### Public API
`WriteTarget { file, cell: CellPath, secret: bool }` (`new`, `with_secret`);
`PlanOptions { root, break_link, allow_outside_state, allow_secret }` (`new(root)` + `with_*`);
`plan_write(&WriteTarget, Op, &DataValue, &PlanOptions) -> Result<WritePlan, CodexError>`
(read-only); `WritePlan { file, adapter, patch, old_bytes_hash, new_bytes, new_bytes_hash,
warnings, meta, cell: String, op, old_bytes, range }` with `render()`/`to_json()`;
`render_plan(&WritePlan) -> String`; `Refusals::classify(&RefusalRequest) -> Option<CodexError>`
and `Refusals::dir_writable(&FileMeta)`; `elevation_command(...)`;
`adapter_for(path, bytes)`; `FileMeta { mode, uid, nlink, is_regular, managed_by_brew }`.

### Decisions (as requested)
1. **What a "root" is in M1** — `PlanOptions::root` is the allowed tree for this target (e.g.
   `~/.config/fish`); the requested path is expanded (`~`, `~/x`; no `~user`, no relative, no
   `..`), the file is `fs::canonicalize`d (must exist: `E_NOT_FOUND`, M1 never creates files), and
   the resolved path must lie inside the canonical root. `allow_outside_state` (the CLI's
   `--allow-outside-state`) is the explicit escape hatch that skips that containment check while
   the rest of the refusal table still applies. `allow_secret` (the TUI's `--reveal`) lets a
   `@secret` target through. The gate's cell is the in-file cell (`root.NAME` for fish,
   `root.a.b` for JSON/TOML); the graph-domain prefix (`shell.fish.config.paths`) is T107's.
2. **Symlink-in-root rule** — the whole path is canonicalized first, so a symlink inside the root
   is followed and the **resolved** file is the target (`plan.file` is the canonical path; the
   alias is reported nowhere else). A symlink that resolves outside the root is `E_UNSAFE_PATH`
   with the resolved target and the root in the message (V45) unless `allow_outside_state`;
   `/nix/store` is checked on both the requested and the resolved path (V33).
3. **`FileMeta` / classifier shape** — `FileMeta` is plain data (`mode & 0o7777`, `uid`, `nlink`,
   `is_regular`, `managed_by_brew` for the `@managed_by=brew` xattr — M1 never reads xattrs so the
   real gate passes `false`; the brew keg path prefixes are checked directly). `Refusals::classify`
   is pure (no I/O) and takes `RefusalRequest { requested, resolved, meta, cell, op, value,
   break_link }`; precedence = the table's order: `/nix/store` (E_MANAGED, hint names the
   `/nix/store/<entry>` store path + `set --detach`) → macOS preferences (E_MANAGED, hint
   `owned by cfprefsd; use \`defaults write <domain> <key> -<type> <value>\``) → SIP (E_FORBIDDEN)
   → `/etc`, `/Library`, `/usr/local/etc` (E_NEEDS_ELEVATION) → Homebrew keg (E_MANAGED, hint
   names `/opt/homebrew/etc/<formula>/<file>` + "replaced on upgrade") → T0 root-0444
   (E_NOT_WRITABLE, hint "owner root (uid 0), mode 0444; run \`sudo codex-elevated …\`") → not
   regular → `nlink > 1` (E_UNSAFE_PATH, hint `nlink=N; replacing breaks the link; pass
   --break-link to proceed`). Directory writability is a separate real check:
   `Refusals::dir_writable` = any write bit in the mode (M1 checks mode bits, not ACLs/euid);
   `E_DIR_NOT_WRITABLE` when none. The adapter's `E_TYPE` is remapped to `E_VALIDATION` (the
   "value fails the node's declared type" row). A pre-existing parse error is `E_PARSE` with the
   adapter's span and the V56 hint ("refusing to edit a file that does not parse; quoting this
   range would lose text") — wrapped as `Coded(E_PARSE)` because `ParseError` carries no hint
   field. The gate's request-level W2 also refuses a type change of an existing (non-null)
   cell: in M1 the cell's current value type is its "declared type" (no schema layer), so `"4"`
   for an integer cell is `E_VALIDATION`.
4. **`--break-link` semantics** — `break_link: false` (default) refuses `nlink > 1` with
   `E_UNSAFE_PATH` and the hint above; `true` proceeds (the plan records `meta.nlink`) and the
   commit (T105) is responsible for the replace-in-place that breaks the link.
5. **Adapter choice** — registry over `FishAdapter/TomlAdapter/JsonAdapter` (static
   `LazyLock`s): extension `.json`/`.toml`/`.fish` (case-insensitive) decides first; otherwise
   `sniff` is run and only a **unique `Strong`** signature is accepted — a `Weak` hit never picks
   an adapter, so `.env`, YAML, plist, CSV, INI and extension-less files are `E_UNSUPPORTED_FORMAT`
   naming the format and its read-only status. `.txt` holding JSON is picked as JSON (Strong).
6. **Hash display** — full 64-hex in the JSON (`base_hash`, `result_hash`); the text footer shows
   the first 16 hex digits of each (the §17.3 display prefix) and the byte counts
   `bytes <old> -> <new>`.
7. **Dry-run format** (pinned by goldens for fish, toml, json):
   ```
   dry-run: set root.PATH on /abs/config.fish (fish)
     anchor: fish_set_values at line 9, col 1
     - set -gx PATH /usr/local/bin /usr/bin /bin
     + set -gx PATH /usr/local/bin /opt/bin /bin
     warnings:
       - multi-writer: PATH is also written at line 8, col 1
     base blake3: <16 hex>  result blake3: <16 hex>  bytes 619 -> 619
     nothing written (dry-run)
   ```
   Header verb is `set`/`append`/`remove`/`rollback`; the anchor position is the line of the
   anchored range and the column of the first non-whitespace byte on that line; the `-`/`+` lines
   are the old line(s) overlapping the anchored range and the same line(s) with the replacement
   spliced in; a zero-length no-op range renders `(no change)`; warnings are `multi-writer: <selector> is
   also written at <line L, col C, …>` / `no-op: <reason>`.
8. **JSON shape** (sorted keys, two-space pretty, trailing newline):
   `{adapter, anchor: {kind, selector}, base_hash, cell, file, new_bytes, old_bytes, replacement,
   result_hash, status: "dry-run", warnings: [{kind, message}]}`; `old_bytes`/`new_bytes` are
   byte counts (integers), `replacement` the exact spliced string.
9. **Request-level W2** — after the adapter's own W1–W6 and W2: parse `new`, read `cell` back by
   selector; `Set`/`Rollback` must equal the requested value (`DataValue` equality is type-strict:
   `Int(4) != Float(4.0) != Str("4")`); `SetAppend` requires the appended entries present (map
   entries equal / element in a list); `SetRemove` requires the removed key/element absent; an
   existing non-null cell must keep its type class (integer/float kept distinct); the result
   length is checked against the 4 MB cap and `patch.result_hash == blake3(new)`,
   `patch.base_hash == blake3(old)`.
10. **Not here (T105)** — `E_BUSY` (lock) and `E_CONFLICT` (re-plan against a changed file);
    `plan_write` writes nothing (asserted: bytes and mtime unchanged for both planned and refused
    targets).

### Tests (33)
Fish golden (golden_config.fish in a temp root): byte-exact plan, warnings, full dry-run and JSON
goldens, unchanged bytes/mtime; fish no-op dry-run and EOF creation lines; TOML and JSON golden
plans with full text + JSON goldens; `.txt` JSON sniff; refusal rows pure: nix store (resolved and
requested), preferences domain (`defaults write` for bool/string/array), SIP, elevation command
lines (`=`, `+=`) for `/etc`, `/usr/local/etc`, `/Library`, brew keg + xattr, T0 root-0444
(including user-0444 not matching), not-regular, hardlink hint + break-link, precedence; gate on
temp files: missing file, `..`, relative, outside root + allow-outside-state, missing root,
`@secret` + allow-secret, symlink-in-root followed, symlink escape + allow, real hardlink +
break-link, unsupported formats (yaml/yml/plist/csv/.env/ini/no-ext), pre-existing parse errors
(toml/json/fish) with span + V56 hint, request-W2 type strictness (json/toml/fish), over-cap file
(cap + actual size in message and hint), unwritable directory, anchor-gone at commit-time
resolution, refused/planned files never modified.
