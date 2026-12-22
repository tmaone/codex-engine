# Implementation-research verification log

Claim verdicts for the implementation research (`docs/20-implementation/research/20-R*.md`). This is
separate from `docs/02-research/verification-log.md` (which holds the specification's `V<n>` rows):
rows here are `IR-V<n>` and belong to the research agenda `R-IMPL-1…14`.

Basis classes: **measured** (host probe, artifact path given) · **published** (URL + date) ·
**modeled** (arithmetic on published inputs, inputs named).

| ID | Claim | Verdict | Basis | Evidence | Report |
|---|---|---|---|---|---|
| IR-V1 | `web_search_plus(provider="keenable")` caps at 10 results per call | confirmed | measured 2026-12-22 | calibration call, `research/PROGRESS.md` §3 | PROGRESS |
| IR-V2 | `web_search_plus(mode="research")` fuses a bounded subset of providers rather than querying all configured ones | confirmed | measured 2026-12-22 | result header `providers=exa,tavily` | PROGRESS |
