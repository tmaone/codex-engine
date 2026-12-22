# 2 — research (`2-research/`): the implementation-research set — protocol, fan-out and report standard

This folder is the **self-contained set of research questions we investigated**: the execution of
the research agenda of `docs/3-implementation/20-codex-engine-implementation-research.md` §6
(`R-IMPL-1` … `R-IMPL-14`). It is stage 2 of `docs/`: stage 1 (`docs/1-specification/`) holds the
specification and its *background* research (chapter annexes, `V` rows); this stage holds the
research done *for the implementation*. Stage 3 (`docs/3-implementation/`) holds the roadmap that
asks the questions and the rounds that consume the answers.

Each agenda item becomes one report `2-R<n>-<slug>.md`; the consolidated master report is
`2-10-implementation-research-report.md`. Item IDs inside the reports stay `R-IMPL-<n>`; the file
ID `2-R<n>` maps 1:1 to it.

## 1. What an item report is

| Part | Required content |
|---|---|
| Front matter table | item id (`R-IMPL-n`, `2-Rn`), roadmap §, rounds it feeds, date, status, evidence grade, fan-out summary (providers used, queries, unique URLs, pages read), host probes run |
| §1 Verdict | three to six sentences: the answer, the decision it settles, confidence |
| §2 The research question | the roadmap question verbatim, then **§2.2 what the question involves**: decomposition into sub-questions `Qn.a`, each with what would answer it and which spec/roadmap decision it moves |
| §3 Background | what the spec v2.6 already commits to (cite `§`), then the state of the field with dates and sources |
| §4 Fan-out method and yield | per-provider yield table (queries, results returned, unique URLs, failures), the query list, extraction counts, fallbacks taken |
| §5 Findings | one numbered subsection per sub-question; every claim carries its basis: a source URL and date, a host measurement, or the word *modeled*/*inferred* |
| §6 Try-outs and evaluation | table: try-out, method, result, verdict, artifact path (`data/…`). Empty only if no executable probe exists, and then say why |
| §7 Observations | what the evidence shows that the question did not ask |
| §8 Suggestions | numbered, each with effort (<1 h / days / week+) and the concrete spec/roadmap change it implies |
| §9 Summary | the findings compressed to bullets |
| §10 Conclusion | position taken, confidence, what evidence would change it |
| §11 Sources | annotated: primary (spec, source code, docs, benchmarks, vendor pages) vs secondary (blogs, threads); date each |
| §12 Proposed change list | spec `§` / roadmap / register rows this research would amend, one row each |

Length: 1,800–3,200 words of body, dense; tables over prose. Nothing is omitted for length —
if an item needs more, split a subsection into `data/` and cite it.

## 2. Fan-out recipe (maximum breadth, lowest tier that works)

Configured search providers at the time of writing: **brave, exa, parallel, keenable, tavily,
firecrawl** (six) plus DonSeTch local MCP. `web_search_plus` with `mode="research"` fuses at most
five providers per call — it is not a broadcast. Maximum breadth therefore means:

1. **Angles.** Write 4–8 distinct queries per item (broad/authoritative, primary source/code,
   benchmark/measurement, failure modes/limitations, community consensus `site:reddit.com` or
   HN, current-year releases). For each angle:
   - `web_search_plus(query, mode="research", count=20)` — fused.
   - `web_search_plus(query, provider=<p>, count=20, detail="links")` for each of the six
     providers; record `results=<n>` and `elapsed_ms`.
2. **Local discovery.** `donsetch_search(query, intent="auto|code|paper|news", max_results=12)`
   for first-party verticals (GitHub, arXiv, HN, StackExchange, crates.io/PyPI).
3. **Read primary sources.** `donsetch_fetch(url, focus=...)` on the 8–15 highest-signal pages;
   `toc=true` + `section=` for long pages. If `donsetch_fetch` returns `ok:false` /
   `content_ok:false` with a wall, escalate to `web_extract_plus(urls=[...], provider="firecrawl")`
   (Tier 3) once — not a retry loop. Reddit URLs: `docs/1-specification/02-research` practice is the
   `parallel-reddit` skill; if it fails, `browser_exec`.
4. **Record everything** in `data/R<n>-fanout.jsonl` (one JSON object per call:
   `{ts, item, angle, query, provider, mode, count, returned, elapsed_ms, error, urls[]}`) and a
   roll-up `data/R<n>-fanout-summary.json`
   (`{item, queries, providers:{name:{calls,results,zero_result_calls,errors,median_ms}}, unique_urls, pages_read, ts}`).
5. **Degradation.** If a provider returns 0 results, errors, or times out, note it and continue —
   never silently substitute. If three or more providers fail for the same query, say so in §4
   and try one reformulation; if quality stays poor because the field is thin (few real sources
   exist), record *thin field* — that is a finding, not a tool failure.

## 3. Evidence discipline

- **Three basis classes, never mixed**: *measured* (host probe with artifact), *published*
  (URL + date), *modeled* (arithmetic on published numbers — label the inputs).
- Every number in a table has a basis cell. `UNVERIFIED` where a claim came from an aggregator
  or a vendor with no primary confirmation.
- Versions and dates matter: record the version of every tool, model and benchmark cited.
- The spec is the current authority for what the project has chosen — read the cited `§` before
  recommending a change; a suggestion that contradicts a standing decision (e.g. licences are
  never an exclusion reason, soft tiers are soft, no Python at runtime, no external daemon behind
  the model runtime) must say so explicitly.

## 4. Host probes

- Host: macOS 27.3.1, Apple M1, 16 GB RAM, arm64; `rustc` 1.100.1; Python 3.14.9; llama.cpp
  CLI 1.2.0 installed. No local GGUF/MLX weights present at the start.
- Probes must be **reversible**: write outputs to `data/`, leave no files in the repo
  root, no package installs, no container pulls, no model downloads above 200 MB without the
  owner's approval — where a measurement needs a bigger download, record it as a *blocked probe*
  with the exact command and expected cost, and estimate from published numbers instead.
- Baseline what you touch (disk, store sizes) and report it.
