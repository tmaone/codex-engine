---
id: "D247"
type: "dec"
title: "M2 recall engine: §25.3 routing, merge by cell_path with the winning route's match (Hybrid reserved), more-collapse on >3 hits per source, hint templates, shell-view alias fallback, --route semantic refused (M3)"
status: "agreed"
defined_in: "§25.2"
reason: "M2-RESULTS.md (ORD-123)"
refs: ["25.1", "25.2", "25.3"]
---

`recall(layout, query, options) -> RecallResult { cards, route_used, total }`, `RecallRoute { Auto, Fuzzy, Lexical }`. Routing (with the dictionary): LiteralPath → exact card only (`cell_path_exact` lookup); PathPrefix → fuzzy restricted to the prefix; NameIsh → lexical + fuzzy merged; NaturalLanguage → lexical; FlagLookup/PackageIntent → lexical fallback (M6/M5). `--route fuzzy|lexical` forces one stage (used by the eval); `--route semantic` → `E_VALIDATION` "semantic route is not enabled" until M3. Merge: union by `cell_path`, the winner's score and `match` (a fuzzy hit never becomes `Hybrid`); ties higher score, shorter path, lexicographic. Collapse: hits sharing a `source` file (>3) become one card — the top-ranked — with `more: n`; `total` counts the collapsed result. Card assembly: `rank` 1..n, 80-char preview, generated `hint` per domain (config: `codex get <path> · codex set <path> = …`; fn: `call <path>(…)`; env: `codex get env.<KEY>`), `stale = false`, `epoch` from the doc. Shell-view alias fallback: `shell.fish.config.<key>` (`.paths` = `PATH`) resolves to the canonical `config."<file>".<key>` cell when the alias is not a dictionary entry. CLI: `codex recall <query> [--json] [--limit N] [--route …]`; no results → note on stderr.