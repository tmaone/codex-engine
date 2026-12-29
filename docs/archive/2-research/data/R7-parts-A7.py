import json

TS = "2026-12-22T19:11:00Z"
Q = "ROME MEMIT knowledge editing limitations does not unlearn knowledge removal LLM model editing evaluated as unlearning"
rows = [
 ("research", "research", 20, 20, 20381, [
  "https://arxiv.org/abs/2505.19855",
  "https://arxiv.org/html/2512.20794v1",
  "https://dl.acm.org/doi/10.1609/aaai.v40i44.41097",
  "https://ojs.aaai.org/index.php/AAAI/article/download/41097/45058",
  "https://direct.mit.edu/tacl/article/doi/10.1162/tacl_a_00644/120576/Evaluating-the-Ripple-Effects-of-Knowledge-Editing",
  "https://dspace.mit.edu/bitstream/handle/1721.1/159086/hossain-shossain-meng-eecs-2025-thesis.pdf",
  "https://proceedings.iclr.cc/paper_files/paper/2024/file/c652e5f62fd1f5acbbf0d6413a1113e7-Paper-Conference.pdf",
  "https://aclanthology.org/2025.naacl-long.325.pdf",
  "https://awesomepapers.io/machine-learning/papers/2505.19855",
  "https://aclanthology.org/2025.acl-long.868.pdf",
  "https://prakashkagitha.github.io/llm-stack-book/13-interp-safety-gov/02-knowledge-editing-unlearning.html",
  "https://machine-unlearning.shreyanbasuray.com/unlearning/editing-vs-unlearning/",
  "https://arxiv.org/pdf/2505.19855",
  "https://arxiv.org/html/2505.19855v1",
  "https://arxiv.org/pdf/2512.20794",
  "https://arxiv.org/html/2401.07453v4",
  "https://arxiv.org/abs/2505.19855v1",
  "https://arxiv.org/pdf/2309.17410",
  "https://arxiv.org/html/2408.07413v3",
  "https://aclanthology.org/2024.findings-acl.902.pdf"]),
 ("brave", "provider-links", 20, 18, 284, [
  "https://arxiv.org/pdf/2505.19855",
  "https://arxiv.org/html/2401.07453v4",
  "https://arxiv.org/html/2512.20794v1",
  "https://arxiv.org/html/2510.02392v3",
  "https://arxiv.org/html/2606.23276",
  "https://mlsys.cst.cam.ac.uk/publications/li2026-editing-as-unlearning/"]),
 ("exa", "provider-links", 20, 20, 704, [
  "https://arxiv.org/html/2411.12103v2",
  "https://aclanthology.org/2025.emnlp-main.577.pdf",
  "https://arxiv.org/abs/2505.12636",
  "https://arxiv.org/html/2410.12949v2",
  "https://arxiv.org/html/2506.01386v2",
  "https://direct.mit.edu/tacl/article/doi/10.1162/tacl_a_00644/120576/Evaluating-the-Ripple-Effects-of-Knowledge-Editing"]),
 ("parallel", "provider-links", 20, 20, 527, [
  "https://aclanthology.org/2025.emnlp-main.985.pdf",
  "https://aclanthology.org/2026.findings-acl.543.pdf",
  "https://dl.acm.org/doi/full/10.1145/3698590",
  "https://aclanthology.org/2024.findings-emnlp.550.pdf",
  "https://aclanthology.org/2024.emnlp-main.906.pdf",
  "https://arxiv.org/html/2609.18985"]),
 ("keenable", "provider-links", 20, 10, 555, [
  "https://arxiv.org/pdf/2605.18879v1",
  "https://mdpi.com/2079-9292/15/16/3643",
  "https://nips.cc/virtual/2025/128584",
  "https://arxiv.org/html/2605.28839",
  "https://doi.org/10.1609/aaai.v40i44.41097",
  "https://machine-unlearning.shreyanbasuray.com/unlearning/editing-vs-unlearning"]),
 ("tavily", "provider-links", 20, 20, 173, [
  "https://www.longtermwiki.com/wiki/capability-unlearning",
  "https://github.com/ZeeJoww/agent-memory-privacy/blob/main/reports/2026-06-frontier-survey.en.md",
  "https://openreview.net/forum?id=24CRRJuPM2",
  "https://scalable-model-editing.github.io/catastrophic",
  "https://www.alphaxiv.org/abs/2505.19855"]),
 ("firecrawl", "provider-links", 20, 20, 3482, [
  "https://arxiv.org/html/2310.02129v5",
  "https://arxiv.org/html/2406.18221v1",
  "https://www.catalyzex.com/paper/editing-as-unlearning-are-knowledge-editing",
  "https://scalable-model-editing.github.io/catastrophic/"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A7", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
