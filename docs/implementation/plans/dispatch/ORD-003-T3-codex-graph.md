# ORD-003 — T3: `codex-graph` (env / fs / bin resolvers, mounts, epochs)

status: queued for the development session · milestone: M0 · refs: M0-DoR D3 + T3; spec
§7.1, §7.2 (domains, subpaths), §7.4 (facets), §17.3; R1 (a domain with no provider exists — reports
`absent`, never an error), R14 (skeletons only)

## Goal
The resolution layer between `codex-proto` and the CLI: `Resolver` trait, `Mount` (domain → provider
or absence), `Epoch` counter; resolvers for `env`, `fs`, `bin`.

## Scope (allowed paths)
`crates/codex-graph/**`, `crates/codex-proto/**` (only if a type is missing), root `Cargo.toml`/`Cargo.lock`
(add the crate dep), this order file, one line in `plans/NEXT-STEPS.md`. No CLI code (T4), no harness.

## What to build
- `Resolver` trait (`resolve(path) -> Cell`, `children(path)`, facets), `Mount`, `Epoch`.
- **env**: process environment, `$PATH` split (`,`/`:` platform separator), `/etc/shells`, `$SHELL`,
  `$PWD` — skeletons per **R14**: no file parsed, no package manager touched, no `--help` run.
- **fs**: files/dirs; `~` = home; stat facts (`@kind`, `@mtime`, `@size`); `@hash` only on request
  (blake3); children listing; symlink handling stated; never read a file's contents to answer a stat.
- **bin**: `$PATH` executables by name (file list + stat), first hit wins on duplicates, dedupe by
  final path.
- A domain with no provider exists and reports absence per R1 (kind/status null with reason).
- **Tests**: unit per resolver on fixture env/tree; host integration (env.PATH, fs.~, bin); epoch
  behaviour; absence semantics.

## Acceptance
`cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
green; no `unsafe`; no panics on bad input; deps only from M0-DoR §3. Append `## ACK` and `## RESULT`
(commit sha, commands + outcomes, decisions, next step) to this file; commit + push `main`.

Executor: the **development** session (formerly implementation), working sequentially in the main checkout on branch `main`; persona per repo `AGENTS.md` (name your principal mode(s) first line); commit + push `main`. Kanban is the ledger only; the researcher verifies and folds.

Env: host macOS arm64, cargo 1.101; ultra GPU job running (do not touch); Lima VMs stopped except when this order says otherwise; colima/dockhand running (do not touch); repo main includes T2 merged (`a6edc8e`) and this order.

## ACK
accepted — 2026-12-29, development session (mode: implement + verify). Scope as written:
`crates/codex-graph/**`, `crates/codex-proto/**` (one type change, see RESULT), root `Cargo.toml`/`Cargo.lock`,
this file, one line in `plans/NEXT-STEPS.md`. ACK recorded together with RESULT in the same commit.

## RESULT
commit `fa8f6bf` (on `main`; this RESULT rides in the docs commit after it).

**Files**
- `crates/codex-graph/Cargo.toml` — deps: `codex-proto` (path), `blake3 = "1.8"`; dev: `tempfile = "3"` (both M0-DoR §3).
- `crates/codex-graph/src/lib.rs` — crate docs + decisions; `resolver.rs` (`Resolver` trait: `domain`,
  `resolve(path) -> Cell`, `children(path)`, `facets(path, wanted)`; `nearby` edit-distance ≤ 2 helpers);
  `mount.rs` (`Mount` provider / absent; `absent_cell`); `env.rs`, `fs.rs`, `bin.rs`, `graph.rs`; inline unit
  tests (44) + `tests/host.rs` (7 integration tests).
- `crates/codex-proto/src/cell.rs` + `lib.rs` — `Cell.kind: CellKind` → `Option<CellKind>` and
  `Cell::new_absent(path)` (the missing type: an absent domain / an optional-miss must have *no* kind per R1 and
  §7.2, and `CellKind` is a closed vocabulary of §7.4). `Cell::new`/`with_basic_facets` signatures unchanged;
  serialises `"kind": null`; one new test (proto suite 85 → 86).

**Commands + outcomes** (macOS arm64, cargo 1.101.0)
- `cargo fmt --all -- --check` → clean
- `cargo clippy --workspace --all-targets -- -D warnings` → clean
- `cargo test --workspace` → codex-graph 44 unit + 7 host integration passed; codex-proto 86 passed; 0 failed
- no `unsafe` (workspace lint `unsafe_code = "deny"`); no new public `unwrap`/`panic!` on input paths (bad paths →
  `CodexError`; tests only panic on fixtures)

**Decisions (spec silent or open)**
1. **Absence (R1)** — a registered domain with no provider resolves at *any* path to a `Cell::new_absent`
   node: kind `None` (`@kind` null with reason "absent: domain `x` has no provider…"), `@value` null,
   `@status = "absent"`, `@managed_by = "none"`, `@desc` generated, `children` = `[]`. Not an error. A root not
   registered at all → `E_UNKNOWN_DOMAIN`.
2. **Registry** — `KNOWN_DOMAINS` (16): `sys env fs bin config shell pkg comp ctx fn jobs dev container net lib user`
   (§7.5 + C87-22 + §7.12 `lib` + SR-10 `user`). `Graph::host()` provides `env`, `fs`, `bin`; the other 13 are
   mounted absent. `Graph::new()` starts empty; `mount`/`mount_absent`/`domains`/`mount_of`/`epoch`/`bump`/
   `resolve`/`resolve_str`/`children`/`facets`.
3. **Domain roots** are containers: kind `directory`, value null (`fs` root = real `/`).
4. **env** — snapshot of the process env (`from_process`) or injected (`from_vars`), so tests are deterministic.
   `env.PATH` is `List[Path]` split with the platform separator (`std::env::split_paths`, §7.5), empty components
   dropped; every other var is `Str`. `@source = "daemon"` (§9.6), `@stale_after` = capture epoch, `@tier = 2`.
   `/etc/shells` read line-wise at construction and exposed as `EnvResolver::login_shells()` (no cell path minted —
   `shell` owns it, absent in M0). `$SHELL`/`$PWD` are ordinary vars of the snapshot. Missing var → `E_NOT_FOUND`
   with edit-distance ≤ 2 candidates.
5. **fs** — `lstat` only (`symlink_metadata`); `~` segment and quoted `"~/…"` keys expand to home; absolute keys
   replace the current path. Symlinks are not followed: kind `file`, `@desc = "symbolic link → <target>"`, a
   symlinked directory has no children; paths *through* a symlinked directory still resolve (OS follows the
   intermediate component). `@size`/`@mtime` = lstat bytes / Unix seconds (Int); `@ext` null with reason for
   directories / extension-less files; `@hash` null ("not computed: hash is computed on request only") until
   `facets(path, [Facet::Hash])` computes blake3 (streamed, 16 hex chars). Index/wildcard/range segments →
   `E_NOT_FOUND` (not in M0). Dotted names need quoting (§7.2): `fs.~."a.txt"`. Unreadable file: stat still works,
   hash → null "unavailable: cannot read the file: …" (tested with mode 000).
6. **bin** — index built at construction (`new(dirs)` no extras, `from_env()` = `$PATH` + `/opt/homebrew/bin`,
   `/usr/local/bin` when absent, §7.5). Directories canonicalised and deduped by final directory path; entries
   that `stat` (following symlinks) as executable regular files (`+x` on Unix); first hit per name wins; command
   value = the PATH entry (not the canonical target). No `--help`, nothing executed.
7. **Ordering** — `children` sorted byte-lexicographically by canonical cell path string (§7.2, NFR12; quoted
   keys sort by their quoted text, hence the explicit re-sort instead of map order).
8. **Optional segments (§7.2 `?`)** — a missing child behind an optional segment returns a kind-less, null-valued
   cell with the reason instead of `E_NOT_FOUND` (all three resolvers).
9. **Epoch** — `Graph` owns the proto `EpochClock`; every `resolve`/`children`/`facets` return stamps `@epoch`;
   `bump()` advances; already-returned cells are not mutated (tests cover all three).
10. **`facets()`** — returns the skeleton facets plus the requested ones; uncomputed ones become `null` with a
    reason (R10 via `Cell::set_null_facet`, so `@desc` says why when not authored).

**Next step**: ORD-004 (T4 `codex-cli` `get`/`tree`) — `Graph::resolve_str`/`children`/`facets` are the surface it
consumes; `fs.~ --depth 2` needs T4's cap/`@truncated` (resolver returns the full listing).
