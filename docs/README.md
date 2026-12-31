# codex-engine — documentation

Four areas, one source of truth.

| area | for | what |
|---|---|---|
| **`design/`** | a human reader | the reading edition: overview, five spec areas, annexes, the research dives. Generated text + short tours. |
| **`implementation/`** | the agent and the implementation | the source of truth: the spec in section chunks, the records (R/D/Q/NFR/SR), protocols, plans, the index. |
| **`archive/`** | provenance | the pre-reorg tree (specs v0.1–v3.13, protocols, all research, analyses) — frozen, read-only history. |
| **`assets/`** | the brand | the mark (the symbol), the lockups, favicons, the OG card and the usage rules — [`assets/README.md`](assets/README.md) |

## How to query (from the repo root)

```
python3 tools/docs/search.py "prompt synthesis budget"     # ranked hits (records + sections)
python3 tools/docs/get.py §35.3                            # one section (or §35 for the chapter)
python3 tools/docs/get.py D141                             # one record
python3 tools/docs/check.py                                # coverage: undefined ids, duplicates, statuses
python3 tools/docs/build.py                                # rebuild edition, index, coverage, SR register
python3 tools/docs/build_design.py                         # rebuild design/ from implementation/spec
```

The guide to measuring done is `implementation/plans/SCORECARD.md` (refreshed with
`python3 tools/docs/scorecard.py`).

`docs/implementation/README.md` explains the layout; `docs/implementation/AGENTS.md` is the short
recipe for agents. `docs/design/README.md` is the reader's entry point.

The previous layout is preserved verbatim under `docs/archive/` (git tag `pre-reorg`).

## Releases

The software version is `0.1.0-rc.1` (root `Cargo.toml`, `codex --version`). Releases are tagged
`vX.Y.Z` and published by `.github/workflows/release.yml` with tarballs + `.sha256`; the Homebrew
formula and the Linux unit live in `packaging/` (`packaging/README.md`). The process is in
`RELEASING.md` and the history in `CHANGELOG.md`.

Brand assets live in `docs/assets/` — the symbol, the lockups, the favicons, the OG card and the
usage rules (`assets/README.md`); regenerate them with `python3 docs/assets/make_assets.py`.
