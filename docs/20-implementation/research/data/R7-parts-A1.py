import json

TS = "2026-12-22T19:05:00Z"
Q = "GDPR Article 17 right to erasure EDPB guidelines machine unlearning deletion of derived data"
rows = [
 ("research", "research", 20, 20, 8293, [
  "https://keferboeck.com/en-gb/articles/gdpr-and-ai-right-to-be-forgotten-now-means-unlearning",
  "https://iagovernance.com/en/blog/gdpr-ai-models-right-to-erasure/",
  "https://www.edpb.europa.eu/system/files/2025-01/d2-ai-effective-implementation-of-data-subjects-rights_en.pdf",
  "https://www.edps.europa.eu/data-protection/technology-monitoring/techsonar/machine-unlearning_en",
  "https://www.sciencedirect.com/science/article/pii/S026736492300095X",
  "https://www.edpb.europa.eu/system/files/documents/2026-02/edpb_cef-report_2025_right-to-erasure_en.pdf",
  "https://www.armingaud-avocat.fr/SiteMap/3-Guidelines/EDPB-Guidelines/AI-Complex-Algorithms-and-effective-Data-Protection-Supervision---Effective-implementation-of-data-subjects%E2%80%99-rights",
  "https://cnil.fr/en/ensuring-and-facilitating-exercise-data-subjects-rights",
  "https://arxiv.org/pdf/2612.05616",
  "https://arxiv.org/html/2612.05616",
  "https://digitalcommons.law.uw.edu/cgi/viewcontent.cgi?article=2162&context=faculty-articles",
  "https://sota.io/blog/eu-ai-act-gdpr-art17-right-erasure-training-data-llm-2026",
  "https://doi.org/10.1016/j.clsr.2023.105885",
  "https://firmadapt.com/blog/gdpr-right-forgotten-generative-ai-article-17",
  "https://recordoflaw.in/can-you-un-train-an-ai-the-right-to-erasure-and-generative-ai-models/",
  "https://www.leidenlawblog.nl/articles/erasing-personal-data-in-an-ai-era",
  "https://app.deepmox.com/topics/gdpr-right-to-erasure-and-machine-unlearning-f62344af14/chapters/2",
  "https://www.edpb.europa.eu/sites/default/files/files/file1/edpb_guidelines_201905_rtbfsearchengines_afterpublicconsultation_en.pdf",
  "https://www.edpb.europa.eu/system/files/documents/2024-12/edpb%5Fopinion%5F202428%5Fai-models%5Fen.pdf",
  "https://www.edpb.europa.eu/news/edpb-opinion-on-ai-models-gdpr-principles-support-responsible-ai_en"]),
 ("brave", "provider-links", 20, 20, 271, [
  "https://www.edpb.europa.eu/system/files/2025-01/d2-ai-effective-implementation-of-data-subjects-rights_en.pdf",
  "https://www.sciencedirect.com/science/article/pii/S026736492300095X",
  "https://keferboeck.com/en-gb/articles/gdpr-and-ai-right-to-be-forgotten-now-means-unlearning",
  "https://www.edpb.europa.eu/sites/default/files/files/file1/edpb_guidelines_201905_rtbfsearchengines_afterpublicconsultation_en.pdf",
  "https://arxiv.org/pdf/2612.16801",
  "https://arxiv.org/html/2612.16801"]),
 ("exa", "provider-links", 20, 20, 512, [
  "https://www.edps.europa.eu/data-protection/technology-monitoring/techsonar/machine-unlearning_en",
  "https://www.edpb.europa.eu/system/files/documents/2026-02/edpb_cef-report_2025_right-to-erasure_en.pdf",
  "https://www.edpb.europa.eu/system/files/documents/2024-12/edpb%5Fopinion%5F202428%5Fai-models%5Fen.pdf",
  "https://link.springer.com/article/10.1007/s43681-024-00573-9",
  "https://arxiv.org/html/2403.05592",
  "https://whatsnew.cs.kau.se/diva2_2101510.pdf"]),
 ("parallel", "provider-links", 20, 20, 524, [
  "https://eur-lex.europa.eu/eli/reg/2016/679/oj",
  "https://arxiv.org/html/2612.16801",
  "https://ico.org.uk/for-organisations/uk-gdpr-guidance-and-resources/artificial-intelligence/guidance-on-ai-and-data-protection/how-do-we-ensure-individual-rights-in-our-ai-systems",
  "https://arxiv.org/html/2606.05946v1",
  "https://www.edpb.europa.eu/our-work-tools/our-documents/other/coordinated-enforcement-action-implementation-right-erasure_en",
  "https://journals.sagepub.com/doi/10.1177/18479790261468434"]),
 ("keenable", "provider-links", 20, 10, 535, [
  "https://www.edpb.europa.eu/system/files/documents/2025-01/d2-ai-effective-implementation-of-data-subjects-rights_en.pdf",
  "https://arxiv.org/pdf/2612.16801",
  "https://iamvera.ai/blog/right-to-erasure-model-memory-edpb",
  "https://robmelton.com/ai-training-data-and-gdpr-deletion-rights-practical-compliance-when-data-has-already-been-trained",
  "https://dids.de/can-you-really-be-forgotten",
  "https://arxiv.org/pdf/2612.05616"]),
 ("tavily", "provider-links", 20, 20, 198, [
  "https://uygarduzgun.com/blog/tech/machine-unlearning-ai-data-removal",
  "https://www.nature.com/articles/s41746-026-03050-1",
  "https://www.isico.de/en/article/edpb-study-the-right-to-erasure-article-17-gdpr",
  "https://secureprivacy.ai/blog/gdpr-article-17-right-to-erasure-edpb-audit-findings-and-7-compliance-fixes",
  "https://www.linkedin.com/pulse/chapter-2-legal-framework-article-17-gdpr-tudor-mitranescu-6yw9f",
  "https://beyondscale.tech/blog/gdpr-compliance-ai-systems-2026"]),
 ("firecrawl", "provider-links", 20, 20, 5066, [
  "https://www.edpb.europa.eu/news/edpb-identifies-challenges-hindering-the-full-implementation-of-the-right-to-erasure_en",
  "https://www.reedsmith.com/our-insights/blogs/viewpoints/102mm9l/edpb-report-on-the-right-to-erasure-key-takeaways-from-the-2025-coordinated-enfo/",
  "https://eur-lex.europa.eu/EN/legal-content/summary/general-data-protection-regulation-gdpr.html",
  "https://www.robmelton.com/ai-training-data-and-gdpr-deletion-rights-practical-compliance-when-data-has-already-been-trained/"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A1", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
