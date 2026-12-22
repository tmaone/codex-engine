import json

TS = "2026-12-22T19:07:00Z"
Q = "text embedding inversion vec2text verbatim reconstruction membership inference attack embeddings"
rows = [
 ("research", "research", 20, 20, 1227, [
  "https://github.com/vec2text/vec2text",
  "https://arxiv.org/html/2401.12192v3",
  "https://aclanthology.org/2023.emnlp-main.765.pdf",
  "https://aclanthology.org/2023.emnlp-main.765/",
  "https://arxiv.org/pdf/2310.06816",
  "https://tianpan.co/blog/2026/07/02/your-embeddings-are-pii",
  "https://agentstateattack.com/blog/embedding-inversion-attacks-vector-store-memory-reconstruction",
  "https://dl.acm.org/doi/full/10.1145/3705328.3748155",
  "https://proofoftech.org/blog/embedding-inversion-vector-db/",
  "https://www.researchgate.net/publication/417518243_How_Much_Do_Modern_Embeddings_Reveal_Inversion_Attacks_on_Commercial_Embedding_Models",
  "https://arxiv.org/html/2004.00053v2",
  "https://arxiv.org/abs/2402.12784",
  "https://arxiv.org/abs/2611.05716",
  "https://arxiv.org/html/2607.01276v1",
  "https://aclanthology.org/2024.acl-long.230/",
  "https://arxiv.org/html/2507.07700v1",
  "https://aclanthology.org/2026.blackboxnlp-1.6/",
  "https://aclanthology.org/2024.acl-long.422.pdf",
  "https://arxiv.org/abs/2305.03010",
  "https://aclanthology.org/anthology-files/pdf/emnlp/2023.emnlp-main.765.pdf"]),
 ("brave", "provider-links", 20, 19, 284, [
  "https://aclanthology.org/2023.emnlp-main.765.pdf",
  "https://arxiv.org/pdf/2310.06816",
  "https://arxiv.org/abs/2611.05716",
  "https://arxiv.org/html/2607.01276v1",
  "https://arxiv.org/html/2310.06816v1",
  "https://arxiv.org/html/2401.12192v3"]),
 ("exa", "provider-links", 20, 20, 548, [
  "https://aclanthology.org/2024.acl-long.230/",
  "https://arxiv.org/abs/2602.01757",
  "https://arxiv.org/html/2504.00147",
  "https://arxiv.org/abs/2305.03010",
  "https://arxiv.org/pdf/2109.10104",
  "https://www.cs.purdue.edu/homes/dgleich/publications/Song%202026%20-%20source%20inversion.pdf"]),
 ("parallel", "provider-links", 20, 20, 566, [
  "https://arxiv.org/html/2004.00053",
  "https://arxiv.org/html/2504.00147",
  "https://dl.acm.org/doi/10.1145/3673791.3698414",
  "https://aclanthology.org/2024.emnlp-main.126",
  "https://aclanthology.org/2022.finnlp-1.4.pdf",
  "https://aclanthology.org/2023.findings-acl.881"]),
 ("keenable", "provider-links", 20, 10, 457, [
  "https://arxiv.org/html/2611.05716",
  "https://arxiv.org/html/2502.11308",
  "https://arxiv.org/pdf/2502.11308v2",
  "https://aclanthology.org/2024.acl-long.422.pdf",
  "https://aclanthology.org/2025.acl-long.1185.pdf",
  "https://ojs.aaai.org/index.php/AAAI/article/view/40876/44837"]),
 ("tavily", "provider-links", 20, 20, 168, [
  "https://appscale.blog/en/blog/embedding-inversion-pii-leakage-vector-databases-defence-2026",
  "https://copilot-autogent.github.io/ai-security-blog/blog/rag-privacy-attacks-retrieval-data-exfiltration",
  "https://www.llms.blog/posts/embedding-inversion-in-production-rag-architecture-reconstruction-risks-and-vector-defense-strategies",
  "https://adversarialml.dev/posts/how-model-inversion-attacks-work",
  "https://genaisecuritylab.com/incidents/vec2text-embedding-inversion"]),
 ("firecrawl", "provider-links", 20, 20, 2507, [
  "https://github.com/kelaasar/embedding-inversion-study",
  "https://github.com/ielab/vec2text-dense_retriever-threat",
  "https://github.com/vec2text/vec2text/issues",
  "https://www.emergentmind.com/topics/vec2text-framework"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A3", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A3", "query": "exact unlearning embeddings vector index SISA machine unlearning deletion guarantee",
                  "provider": "donsetch", "mode": "intent=paper", "count": 12, "returned": 11, "elapsed_ms": None,
                  "error": None, "urls": ["https://ai.stanford.edu/~kzliu/blog/unlearning/", "https://arxiv.org/pdf/1912.03817",
                                          "https://arxiv.org/html/2610.07197", "https://arxiv.org/html/2406.16257",
                                          "https://arxiv.org/pdf/2308.07061", "https://arxiv.org/pdf/2612.32662"],
                  "urls_recorded": "head-6 of 11", "underfilled": True}))
