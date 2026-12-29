# tools/docs — query and build the implementation docs

Run from the repo root.

```
python3 tools/docs/search.py "terms"          # rank hits over records + spec sections
python3 tools/docs/get.py §35.3 | D141        # print a section / a record (or --path)
python3 tools/docs/check.py                   # coverage report
python3 tools/docs/build.py                   # rebuild edition, index, coverage, SR register
python3 tools/docs/build_design.py            # rebuild docs/design from docs/implementation/spec
```

Data: `docs/implementation/` (records, spec sections, protocols, plans). Outputs: `docs/implementation/index/`,
`docs/implementation/spec/edition.md`, `docs/design/*/specification.md`.

Exit code of `check.py`: non-zero when an id is referenced without a record or a record is duplicated.
