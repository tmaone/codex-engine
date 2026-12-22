import json

TS = "2026-12-22T19:06:00Z"
Q = "Forgetful but Faithful auditable personal memory agent deletion audit trail provenance arxiv 2025 2026"
rows = [
 ("research", "research", 20, 20, 2200, [
  "https://arxiv.org/html/2512.12856v1",
  "https://arxiv.org/pdf/2611.20927",
  "https://arxiv.org/abs/2512.12856",
  "https://arxiv.org/html/2611.20927v1",
  "https://pila26-workshop.github.io/assets/papers/auditable-personal-memory.pdf",
  "https://arxiv.org/pdf/2512.12856",
  "https://arxiv.org/abs/2604.16548",
  "https://ar5iv.labs.arxiv.org/html/2512.12856",
  "https://arxiv.org/html/2607.27539",
  "https://ar5iv.labs.arxiv.org/html/2611.20927",
  "https://arxiv.org/html/2607.12204v2",
  "https://www.linkedin.com/pulse/memory-governance-ai-agents-how-build-permissioned-auditable-kumar-qzwnc",
  "https://arxiv.org/html/2605.30771",
  "https://engine.answeragent.ai/blog/provable-forgetting",
  "http://arxiv.org/abs/2602.17692",
  "https://arxiv.org/pdf/2608.25553v1",
  "https://arxiv.org/pdf/2603.11768v1",
  "https://papers.ssrn.com/sol3/papers.cfm?abstract_id=7428966",
  "https://arxiv.org/html/2611.18133v1",
  "https://github.com/attestari/attestari"]),
 ("brave", "provider-links", 20, 20, 683, [
  "https://arxiv.org/html/2512.12856v1",
  "https://arxiv.org/abs/2512.12856",
  "https://www.researchgate.net/publication/398721642_Forgetful_but_Faithful_A_Cognitive_Memory_Architecture_and_Benchmark_for_Privacy-Aware_Generative_Agents",
  "https://arxiv.org/html/2609.04875",
  "https://arxiv.org/html/2606.04990v1",
  "https://arcxiv.org/abs/2611.29804"]),
 ("exa", "provider-links", 20, 20, 542, [
  "https://pila26-workshop.github.io/assets/papers/auditable-personal-memory.pdf",
  "https://arxiv.org/html/2607.27539",
  "https://arxiv.org/html/2607.12204v2",
  "https://arxiv.org/html/2611.18133v1",
  "https://doi.org/10.5281/zenodo.24700241",
  "https://arxiv.org/abs/2611.26983"]),
 ("parallel", "provider-links", 20, 20, 617, [
  "https://arxiv.org/html/2611.20927",
  "https://arxiv.org/abs/2612.16892",
  "https://arxiv.org/html/2610.31366v1",
  "https://arxiv.org/html/2610.21405",
  "https://arxiv.org/html/2610.18052",
  "https://arxiv.org/abs/2612.28144"]),
 ("keenable", "provider-links", 20, 10, 490, [
  "https://arxiv.org/html/2610.31366v1",
  "https://arxiv.org/pdf/2607.18975",
  "https://arxiv.org/abs/2607.27539v3",
  "https://arxiv.org/html/2611.26983v1",
  "https://arxiv.org/html/2512.12856v1",
  "https://openreview.net/attachment?id=uQ4pQIHnNh&name=pdf"]),
 ("tavily", "provider-links", 20, 20, 176, [
  "https://arxiv.org/html/2611.29804",
  "https://arxiv.org/abs/2607.12204v2",
  "https://arxiv.org/html/2604.16548v6",
  "https://arxiv.org/html/2606.24595v2",
  "https://papers.ssrn.com/sol3/papers.cfm?abstract_id=7428966",
  "https://github.com/attestari/attestari"]),
 ("firecrawl", "provider-links", 20, 20, 606, [
  "https://arxiv.org/html/2606.25001v2",
  "https://arxiv.org/html/2608.16551v1",
  "https://arxiv.org/html/2608.08253v1",
  "https://arxiv.org/abs/2607.00605",
  "https://arxiv.org/html/2608.10502v2",
  "https://arxiv.org/html/2609.01836v2"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A2", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A2", "query": "memory deletion unlearning agent memory store auditable forgetting provenance",
                  "provider": "donsetch", "mode": "intent=paper", "count": 12, "returned": 9, "elapsed_ms": None,
                  "error": None, "urls": ["https://arxiv.org/html/2609.04875v1", "https://arxiv.org/html/2602.17692v2",
                                          "https://arxiv.org/html/2604.16548v1", "https://arxiv.org/html/2512.12856v1",
                                          "https://esment.notas.ai/research/a-memory-that-cannot-forget"],
                  "urls_recorded": "head-5 of 9", "underfilled": True}))
