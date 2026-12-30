# Contributing

Codex Engine is a specification-first project: the normative source lives in
`docs/implementation/`, the code in `crates/`. The most useful contribution is still **review** —
disagreements, missing requirements, wrong external facts — and the second most useful is code that
closes a milestone gate.

## Where things are

| Path | What |
|---|---|
| `docs/implementation/spec/edition.md` | the consolidated specification (built from `spec/sections/`) |
| `docs/implementation/records/` | one typed record per truth: `req/`, `dec/`, `q/`, `nfr/`, `sr/` |
| `docs/implementation/plans/` | Definitions of Ready, results, next steps, open items, dispatch orders |
| `docs/design/` | generated reading edition and research reports `2-R*` |
| `docs/archive/` | frozen prior editions — provenance only, never edited |

Query the docs rather than reading the 1 MB edition:

```bash
python3 tools/docs/search.py "<terms>"   # ranked hits over records + spec chunks
python3 tools/docs/get.py §7.2           # one section (or R42, D141, SR-12)
python3 tools/docs/get.py R1             # one record
python3 tools/docs/build.py              # rebuild generated views after doc edits
python3 tools/docs/check.py              # coverage: undefined ids, duplicates
```

## Reviewing

Comment **against an ID**, not a paragraph. Every claim carries a provenance mark and most carry an
identifier, so an item-level objection is cheaper to act on than a rewrite:

| Object | Example comment |
|---|---|
| requirement `R6`, `NFR13` | "this is wrong / missing / should be narrower" |
| decision `D21`, `D23` | "reject — I want X"; the record says what would reverse it |
| open question `Q16` | "close it at L1" — a closed question becomes a decision |
| gap | a section that never got a record |

## Research is the default

Every review round is answered with a **fan-out research pass** — independent surveys plus
verification against primary sources or host probes — and the result is written to
`docs/design/research/2-RNN-*.md` before the specification is revised. Library choices are measured
or probed, not guessed.

## Changing the specification

1. The review or question is recorded as a record (`q/`, `dec/`, `sr/`), status `open` → `agreed`.
2. The change is made in the relevant `docs/implementation/spec/sections/*.md` chunk, the record's
   status and `defined_in`/`refs` updated.
3. `python3 tools/docs/build.py` rebuilds the generated views (`edition.md`, `index/`, contents);
   `check.py` must show no new findings. Generated views are committed **as built** (CI checks).
4. `CHANGELOG.md` gets the entry. The previous consolidated edition is kept in `docs/archive/`.

## Code

Rust 1.101+, workspace at `crates/`. Before opening a pull request:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

CI runs the same on **ubuntu-24.04 and macOS** (`.github/workflows/ci.yml`), plus a docs job. Platform
differences are real — gate macOS-only code with `#[cfg(target_os = "macos")]` so both hosts stay
warning-free, and test the Linux path on a Linux host.

Library code: typed errors (`codex_proto::CodexError`, §17.3 codes), no `unwrap`/`expect` on input,
no `unsafe` unless argued with a `// SAFETY:` comment, rustdoc on public items.

## Commits

Conventional Commits, imperative subject ≤ 72 characters, body explaining *why*:

```
feat(lang): codex-lang front end — lexer, parser, AST spans, canonical writer
fix(write): cfg-gate macOS-only metadata helpers (Linux clippy)
docs(spec): SR-12 folded — default shells, load-order domain, readers
test(write): INV5 two-process interleaving
chore(ci): macOS job in the matrix
```

Types: `feat`, `fix`, `docs`, `test`, `bench`, `chore`, `refactor`. Scopes name the crate, the doc
area or `ci`. One logical change per commit.

## Branches

`main` is always reviewable and CI must be green. Non-trivial work goes on a topic branch and merges
back; nothing is force-pushed to `main`.

## Never

- Rewrite or delete a released specification edition or a record's history (add a new one).
- Renumber an existing ID.
- Hand-edit generated views (`edition.md`, `index/`, `00-contents.md`) — edit the source and run
  `build.py`.
- Edit `docs/archive/` — it is frozen.
- Commit secrets or local tokens; `data/` and local state are git-ignored.

## Licence

By contributing you agree your contribution is licensed under the same terms as the repository:
MIT OR Apache-2.0, at the user's option.
