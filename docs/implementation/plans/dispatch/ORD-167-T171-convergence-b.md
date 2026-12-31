# ORD-167 — T171: Convergence B — ensure managers, man macros, ext licences, dev ensure chains, R178 nix installer, R29, R23

status: queued · milestone: convergence bundle B (carried items from M6, M6.7, M7.5, M8.5) ·
refs: `M6.7-RESULTS.md`, `M7.5-RESULTS.md`, `M6-RESULTS.md`, `M8.5-RESULTS.md` carried lists;
spec §15.4 (ensure chain), §11.4 (grounding extraction), §12.6 (dev.db ensure), §13.8 (nix
installer / `writes[]` options), §8 (verb sequences), §28.3 (jobs); deliverable
`tests/CONVERGENCE-B-EXIT.md`

## Goal
Close the remaining carried items that are small but real:
1. **Ensure for apt/dnf/pacman** (M6.7 carried: only nix/brew invoked) — the ensure chain
   renders the right install argv + preview per modelled manager (dry-run only in tests; never
   actually installs on the runner).
2. **man `.TP`/`.IP` macros** in grounding extraction (M6.7 carried) — option paragraphs from
   the common macros, not just `--help` lines.
3. **Extension licences** (M6.7 carried: `unknown`) — each family TOML / tool entry carries a
   licence; unknown stays explicit.
4. **Content hash as the card cache key** (M6.7 carried: freshness by mtime+path) — the
   invalidated key is `content_hash` when present.
5. **First-start system probe** (M6.7 carried: on demand only) — optional at daemon start, cheap
   (PATH tools only), recorded as a job.
6. **dev ensure chains for the other subdomains** (M7.5 carried: wired for `dev.db` only) and
   `os_dev_baseline` execution planning (report/plan only, no sudo); container `limits` where
   the runtime reports it.
7. **R178 — Nix installer / `writes[]` option ingest** (M8.5 carried): the Nix installer path
   detects and offers install; `writes[]` options are ingested as option metadata (with
   `pkg.nix.option.*` from SR-13).
8. **R29 — ephemeral `nix run`** offer in the plan (job/ensure).
9. **R23 — verb-sequence job body** (M6 carried: partial) — a job defined by a verb sequence in
   `jobs.toml` runs through the same resolver.
~~10. Flake fix~~ — done by the researcher 2026-12-31 (`wait_until` returns bool, 60 s asserts; `upgrade_cli` 6/6).

## Scope (allowed paths)
`crates/codex-intent/**`, `crates/codex-toolchain/**`, `crates/codex-dev/**`,
`crates/codex-pkg/**`, `crates/codex-jobs/**`, `crates/codex-cli/src/{*.rs, tests/*}`,
`README.md`, this order, `plans/NEXT-STEPS.md`, `tests/CONVERGENCE-B-EXIT.md`. No `unsafe`; no
`unwrap`/`expect` in library code; no literal secret-shaped strings; temp fixtures only; never
install packages or touch `/etc`.

## Acceptance
1. ensure renders per-manager argv + preview for brew, nix, apt, dnf, pacman (unit); macOS live
   path unchanged;
2. man `.TP` options extracted from a fixture man page; licences present where known, `unknown`
   explicit;
3. a changed card file (content hash change) re-grounds; unchanged mtime+content serves cache;
4. `dev.<subdomain>` ensure plan for a missing tool (dry-run) names the manager;
5. `jobs.toml` verb-sequence job runs (`codex job run`), result in the audit log;
6. `codex fmt --check`, clippy clean, `cargo test --workspace --no-fail-fast` green; exit doc;
   `## ACK` / `## RESULT`; commit + push `main`.

Executor: **development** session (sequential, `main`); persona per `AGENTS.md`.

## ACK

## RESULT

Delivered on `main`; `tests/CONVERGENCE-B-EXIT.md`; record D0305.

- Items 1–9 above shipped (see the exit doc's table): per-manager ensure argv/preview/undo for brew, nix,
  apt, dnf, pacman; man `.TP`/`.IP` option extraction; family + per-tool licences with `unknown` explicit;
  content-hash card cache key; first-start PATH-only probe recorded as a `system-probe` job run;
  `dev.<subdomain>.ensure` dry-run plans for every subdomain, `dev.baseline` report, container `limits`
  from the runtime's own report; `pkg.nix.installer` offer and `writes[]` option metadata (R178);
  ephemeral `nix run` offer (R29); `jobs.toml` verb-sequence bodies through the codex-lang resolver (R23).
- Tests added: 15 (`crates/codex-{intent,toolchain,dev,pkg,cli}/tests/convergence_b.rs`).
- Workbook: `cargo fmt --all -- --check` clean; `cargo clippy --workspace --all-targets -- -D warnings`
  clean; `cargo test --workspace --no-fail-fast` **1134 passed, 0 failed** (prior 1119 + 15 new).
- Commit on `main`; push blocked by the approval guard.
