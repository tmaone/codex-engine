# Contributing

This repository is **documentation only** until milestone M0. The thing to contribute is review:
disagreements, missing requirements, wrong external facts.

## Research is the default

Since round 3, every review round is answered with a **fan-out research pass** — several
independent surveys plus a verification step against primary sources or host probes — and the
result is written to `docs/1-specification/02-research/<topic>.md` before the specification is revised. It is not
requested per round; a round is not answered without it. The spec cites the annex by section
(`tui annex §3.2`, `cli annex §5`) so the grounding is checkable.

## Reviewing

Comment **against an ID**, not a paragraph. Every claim in the specification carries a provenance
mark and most carry an identifier, so an item-level objection is cheaper to act on than a rewrite:

| Object | Example comment |
|---|---|
| requirement `R6`, `NFR13` | "this is wrong / missing / should be narrower" |
| decision `D21`, `D23` | "reject — I want X"; the Reversal column says what would change it |
| open question `Q16` | "close it at L1" — a closed question becomes a decision |
| gap | the spec-originated sections (§21.3) are the parts the conversation never touched |

File a review as a new `docs/1-specification/01-analysis/review-round-N.md`, and apply it as the next version.

## How an iteration is made

1. A review round is recorded first, verbatim in intent, in `docs/1-specification/01-analysis/review-round-N.md`:
   the comment, its reading, the change it caused, where it landed.
2. The next specification is a **new file** —
   `docs/1-specification/codex-engine-spec-v0.(n+1).md` — never an in-place edit of a released one.
   v0.1 and v0.2 stay on disk so they can be diffed.
3. `docs/1-specification/01-analysis/requirements-register.md` is the living document: IDs are added and amended
   there, never renumbered.
4. `CHANGELOG.md` gets the entry; `docs/1-specification/README.md` gets the new row (and `docs/README.md` if a new stage-level document appears).

## Commits

Conventional Commits, imperative subject ≤ 72 characters, body explaining *why*:

```
docs(spec): v0.3 — close Q15–Q18, add domain registry
docs(analysis): review round 2
docs(research): re-verify provider licences
chore: repo hygiene — licences, editor config
```

Types in use: `docs`, `chore`, `fix` (for factual corrections), `feat` once code exists.
Scopes: `spec`, `analysis`, `research`, `source`, `repo`.

## Branches

`main` is always reviewable. Non-trivial work goes on a topic branch
(`docs/spec-v0.3`, `research/…`) and merges with `--no-ff` so the round stays legible in history.
Nothing is force-pushed to `main`.

## Never

- Rewrite or delete a released specification version (add a new one).
- Renumber an existing ID.
- Commit secrets or local tokens (`.env*`, credential files — they are git-ignored).
- Edit the RTF source under `docs/1-specification/00-source/`; it is the raw export.

## Licence

By contributing you agree your contribution is licensed under the same terms as the repository:
MIT OR Apache-2.0, at the user's option.
