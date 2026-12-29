# ORD-002 — T2: `codex-proto` (values, cells, cell paths, facets, epochs, errors)

status: ready (not yet dispatched) · milestone: M0 · refs: M0-DoR D2 + T2; spec §7.1, §7.2, §7.4,
§17.3; R10 (null-with-reason), R1 (absent ≠ error); §29.2 epoch semantics

## Goal
Implement `crates/codex-proto` — the pure, I/O-free core types of the addressable core: `Value` /
`Node` split (§7.1), `Cell`, the §7.2 cell-path grammar parser, the §7.4 facet set with
null-with-reason (R10), `Epoch`, the §17.3 error taxonomy, and facet-request parsing. No resolvers,
no I/O, no CLI wiring (those are T3/T4).

## Scope (allowed paths)
`crates/codex-proto/**`, `Cargo.toml` (workspace deps needed for this crate), `Cargo.lock`;
append the `## ACK` / `## RESULT` blocks of this file; one line in `plans/NEXT-STEPS.md` ("Done").
Nothing else. Spec/records are read-only for you.

## What to build (per M0-DoR D2 — read it first)
- **Values/nodes (§7.1)**: `Value` crosses a process boundary (Null, Bool, Int, Float, Str, List,
  Map/Table, Path, Bytes?); the in-process `Node`/`Cell` carries path, kind, value, facets. Decide
  the split exactly as §7.1 states it and record any minimal choice you had to make.
- **Cell-path parser (§7.2)** — the path + facet surface only (a strict subset of §8): dotted
  segments, numeric indices, `~`, `@facet`, quoted strings, escapes, `(args)` slot parsed but not
  evaluated. Errors carry a byte span; `E_PARSE` from §17.3.
- **Facets (§7.4)**: all facets of the table (value, type, desc, desc_origin, prev, history, source,
  tier, kind, ext, hash, mtime, size, ops, writable, managed_by, secret, children, truncated,
  epoch, stale, and the job facets) + the extra ones named below the table. A facet that cannot be
  computed is `null` with a reason (R10) — model "why null" explicitly; never fabricate.
- **Epoch**: `u64`, monotonic per state; `@epoch` on a node; no watcher logic here.
- **Errors (§17.3)**: the `E_*` taxonomy (code, message, path?, span?, hint?, candidates?) and a
  typed error enum; the envelope types (`ok/data/epoch/warnings` | `ok/false/error`) belong here or
  in `codex-proto` as you judge — say which in RESULT.
- **Facet requests**: parse `cell@facet`, `@value`, batching (`@type,@desc`) per §7.2/§7.4.
- **Unit tests**: grammar round-trips and failures (escapes, indexes, `~`, facets, spans),
  facet-set completeness against §7.4, null-with-reason, error codes, epoch monotonicity.
- Record the minimal decisions taken where the spec is silent (DoR §5) in `## RESULT`.

## Acceptance
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test
  --workspace` green; new deps only from M0-DoR §3 picks (no new crates without asking).
- No `unsafe` (workspace deny); no panics on malformed input (return errors).
- `NEXT-STEPS.md` Done line updated; commit `feat(codex-proto): …` + push; `## RESULT` with commit
  sha, files, commands + outcomes, decisions, next step.

## Environment (at dispatch)
- Host macOS 27.3.1 arm64; rustc/cargo 1.101; GPU busy with the ultra job (do not touch);
  CPUs 0–1 pinned to the job — keep test builds normal (no parallel heavy jobs).
- No VM needed for T2. Lima VMs stopped; colima/dockhand running (do not touch).
- Repo clean at `df25e09` (research fixes: §17.3 pointer, README, dispatch protocol) — pull first.

## ACK

_(implementation session fills this in: accepted + notes, or status: blocked + questions)_

## RESULT

_(implementation session fills this in)_
