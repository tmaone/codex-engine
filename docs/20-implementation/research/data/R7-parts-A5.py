import json

TS = "2026-12-22T19:09:00Z"
Q = "data deletion propagation derived artifacts efficiently unlearning distilled models LoRA adapter KV cache provenance erasure"
rows = [
 ("research", "research", 20, 20, 3651, [
  "https://arxiv.org/html/2508.12220v1",
  "https://zharf.ai/en/blog/ai-deletion-graph-machine-unlearning",
  "https://doi.org/10.2139/ssrn.7653678",
  "https://pypi.org/project/tombstone-erase/",
  "https://delong-l.github.io/papers/lora-unlearning/paper.pdf",
  "https://arxiv.org/abs/2609.04875",
  "https://arxiv.org/abs/2503.22539",
  "https://arxiv.org/pdf/2607.27539",
  "https://arxiv.org/abs/2609.30909",
  "https://arxiv.org/pdf/2512.07374",
  "https://arxiv.org/html/2601.21283v2",
  "https://arxiv.org/html/2604.21571v1",
  "https://arxiv.org/pdf/2404.08417",
  "https://arxiv.org/html/2602.07058v1",
  "https://www.lotharschulz.info/wp-content/uploads/OWASP-GenAI-Data-Security-Risks-and-Mitigations-2026-v1.0.pdf",
  "https://www.researchgate.net/publication/394577952_The_Illusion_of_Unlearning",
  "https://www.pnas.org/doi/10.1073/pnas.2307304121",
  "https://arxiv.org/html/2606.17034",
  "https://arxiv.org/pdf/2610.19072",
  "https://ssrn.com/abstract=7676078"]),
 ("brave", "provider-links", 20, 19, 261, [
  "https://arxiv.org/pdf/2508.12220v1",
  "https://zharf.ai/en/blog/ai-deletion-graph-machine-unlearning",
  "https://repost.aws/questions/QUm4WsLTiFTCKArfNhGlziTQ/best-ways-to-do-model-unlearning-llm-in-cases-where-data-deletion-is-required-from-dsr",
  "https://blog.traversaal.ai/agent-memory-erasure-broken-afterdeletebench-deletion-vs-forgetting/",
  "https://arxiv.org/html/2611.28650",
  "https://arxiv.org/html/2411.08443v2"]),
 ("exa", "provider-links", 20, 20, 566, [
  "https://arxiv.org/html/2506.06278v2",
  "https://arxiv.org/html/2607.28829v1",
  "https://arxiv.org/html/2602.17692v2",
  "https://github.com/abhiavi/google-sovereign-portfolio/blob/main/track12_vertex_machine_unlearning/track12_vertex_machine_unlearning.md",
  "https://proceedings.neurips.cc/paper_files/paper/2025/file/67182d38f943d51ff5f1896841751243-Paper-Conference.pdf",
  "https://arxiv.org/html/2604.21571"]),
 ("parallel", "provider-links", 20, 20, 610, [
  "https://assets-eu.researchsquare.com/files/rs-11933120/v1_covered_f35aeec0-726f-4921-8598-ede2527bf7c3.pdf",
  "https://graphwiz.ai/content/graph-security/right-to-be-forgotten-knowledge-graph",
  "https://aclanthology.org/2023.emnlp-main.738.pdf",
  "http://proceedings.mlr.press/v202/chourasia23a/chourasia23a.pdf",
  "https://proceedings.iclr.cc/paper_files/paper/2026/file/b760de0a1126a3df214b334901b2a986-Paper-Conference.pdf",
  "https://arxiv.org/html/2607.13037"]),
 ("keenable", "provider-links", 20, 10, 480, [
  "https://assets-eu.researchsquare.com/files/rs-11933120/v1_covered_f35aeec0-726f-4921-8598-ede2527bf7c3.pdf",
  "https://arxiv.org/pdf/2610.19072",
  "https://ssrn.com/abstract=7676078",
  "https://mdpi.com/2079-9292/15/16/3643",
  "https://arxiv.org/html/2606.17034v3",
  "https://arxiv.org/pdf/2607.28829.pdf"]),
 ("tavily", "provider-links", 20, 20, 164, [
  "https://github.com/dhruv-decoder/verifiable-erasure",
  "https://petronellatech.com/blog/clear-the-plate-enterprise-ai-unlearning-across-fine-tunes-rag-and",
  "https://www.aiengineltd.com/blog/ai-data-deletion-erasure-propagation-uk",
  "https://www.emergentmind.com/topics/eraselora",
  "https://eureka.patsnap.com/report-research-on-validating-data-deletion-propagation-in-cloud-collaboration",
  "https://bilwasiva.github.io/2026-11-27-can-ai-really-forget-machine-unlearning"]),
 ("firecrawl", "provider-links", 20, 20, 3817, [
  "https://openaccess.thecvf.com/content/CVPR2026/html/Wang_VL-Eraser_Vacuum_Distillation_for_Machine_Unlearning_in_Vision-Language_Models_CVPR_2026_paper.html",
  "https://arxiv.org/html/2606.05698v1",
  "https://proceedings.mlr.press/v202/chourasia23a.html",
  "https://ojs.aaai.org/index.php/AAAI/article/view/35277/37432"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A5", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A5", "query": "data lineage provenance deletion propagation derived data machine unlearning lineage compliant erasure",
                  "provider": "donsetch", "mode": "intent=paper", "count": 12, "returned": 11, "elapsed_ms": None,
                  "error": None, "urls": ["https://zharf.ai/en/blog/ai-deletion-graph-machine-unlearning",
                                          "https://arxiv.org/pdf/2611.18133v1",
                                          "https://blog.pebblous.ai/blog/token-level-provenance-unlearning/en/",
                                          "https://www.ieee-security.org/TC/SP2015/papers-archived/6949a463.pdf"],
                  "urls_recorded": "head-4 of 11", "underfilled": True}))
