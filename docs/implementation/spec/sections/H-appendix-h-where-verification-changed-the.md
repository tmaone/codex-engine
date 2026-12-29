## Appendix H — Where verification changed the design

Full evidence in `02-research/verification-log.md`. Fifteen claims were corrected; five changed a
decision:

1. **Homebrew keeps only names locally** (V28) and **nixpkgs has no local descriptions at all**
   (V32) → the "50k-description seed" is withdrawn; descriptions become an explicit, timestamped
   fetch (D9, §25.7).
2. **`brew search --formulas` is not a valid flag** (V29) → the example command is fixed to
   `--formula --cask`, and the cache is preferred over a subprocess.
3. **The reranker is 1.1 GB fp32, jina base code is 162 MB quantised** (V22) → the earlier "450 MB
   total" budget was wrong; the reranker is optional (D11, NFR6).
4. **tantivy has no vector field** (V21) → the vector store is our own sidecar, with 1-bit codes
   and an exact scan (D13, §25.5).
5. **MCP's stable revision is stateless 2026-07-28** (V40–V44) → tools take handles as arguments,
   confirmation is a bound one-shot token, subscriptions go through `subscriptions/listen`, and
   `ttlMs`/`cacheScope` are mandatory (D18).

Round 3's verification corrected a description rather than a decision: what looked like a Plan 9
title bar is acme's tag line and the histogram window is `stats(8)` (V67) — the spec's Plan 9 hint
was reworded accordingly. Rows V72–V78 record the session-format and metric facts (§22, §21.14) and
the host probes they rest on (`02-research/data/metric-widget-probes.json`).

Also corrected without changing a decision: Nim's YRC has no Lean proof (V2); "Nushell 0.117 made
cell paths first-class" is false (V8 — the model predates it); the nu crates are not practical to
embed (V16); `serde_yaml` is archived (V18); fastembed has no `jina-code-embeddings-0.5b` and no
binary quantisation (V22); nucleo's 6× is against skim, not fzf (V23); `tui-textarea` is
unmaintained (V26); `atomic-write-file` does not carry xattrs (V27, V36); JDK 27's structured
concurrency is a preview (V7); `codex` is taken on crates.io and GitHub (V58).

---
