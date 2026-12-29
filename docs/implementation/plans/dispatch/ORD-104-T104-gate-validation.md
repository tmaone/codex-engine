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
