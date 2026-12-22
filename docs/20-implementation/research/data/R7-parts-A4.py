import json

TS = "2026-12-22T19:08:00Z"
Q = "Qdrant delete points segment merge optimizer tombstone pgvector VACUUM dead tuples Milvus delete durability"
rows = [
 ("research", "research", 20, 20, 5887, [
  "https://tippel.ai/articles/vector-database-deletion-gdpr-article-17.html",
  "https://particula.tech/blog/vector-database-gdpr-erasure-hnsw-soft-delete",
  "https://qdrant.tech/documentation/ops-optimization/optimizer/index.md",
  "https://qdrant.tech/documentation/concepts/optimizer/",
  "https://dreaming.press/posts/right-to-be-forgotten-vector-database.html",
  "https://aicassindra.com/blogs/ai-data/index-freshness.html",
  "https://deepwiki.com/pgvector/pgvector/7.2-index-maintenance-and-vacuum",
  "https://github.com/MemMachine/MemMachine/pull/1657",
  "https://classicdba.com/database-management/deleting-vectors-without-surprises-how-pgvector-10-qdrant-weaviate-and-milvus-clean-up-after-a-delete",
  "https://dev.to/grfdsasdvef/qdrant-vs-milvus-vs-pgvector-100m-vector-hann-throughput-and-p99-latency-383p",
  "https://multigrid.ai/learn/delete-from-vector-index",
  "https://github.com/qdrant/qdrant/issues/4081",
  "https://deployopen.com/open-source/qdrant/operations-and-monitoring/optimizer-and-vacuum",
  "https://gist.github.com/AaradhyaSaxena/4dc701739d941e811efe8ac80eb39147",
  "https://adroit.io/field-notes/vector-index-delete-vs-erasure-2026",
  "https://github.com/orgs/qdrant/discussions/5441",
  "https://qdrant.tech/documentation/manage-data/points/",
  "https://github.com/milvus-io/milvus/discussions/28374",
  "https://github.com/milvus-io/milvus/discussions/24875",
  "https://github.com/orgs/qdrant/discussions/5257"]),
 ("brave", "provider-links", 20, 20, 693, [
  "https://qdrant.tech/documentation/concepts/optimizer/",
  "https://api.qdrant.tech/api-reference/points/delete-vectors",
  "https://qdrant.tech/documentation/faq/qdrant-fundamentals/",
  "https://github.com/qdrant/qdrant-client/issues/239",
  "https://github.com/qdrant/qdrant/issues/3273",
  "https://qdrant.tech/documentation/concepts/"]),
 ("exa", "provider-links", 20, 20, 536, [
  "https://system-in-miniature.github.io/mini-qdrant/tutorial/04-segments/",
  "https://deepwiki.com/milvus-io/milvus/6.4-l0-segments-and-delete-propagation",
  "https://github.com/pgvector/pgvector/blob/master/src/hnswvacuum.c",
  "https://milvus.io/blog/2022-02-07-how-milvus-deletes-streaming-data-in-distributed-cluster.md",
  "https://milvus.io/blog/2022-2-21-compact.md",
  "https://github.com/milvus-io/milvus/discussions/19048"]),
 ("parallel", "provider-links", 20, 20, 535, [
  "https://www.postgresql.org/docs/current/sql-vacuum.html",
  "https://qdrant.tech/documentation/operate-and-maintain/predictable-search-latency",
  "https://github.com/qdrant/qdrant/blob/master/lib/shard/src/optimizers/vacuum_optimizer.rs",
  "https://github.com/qdrant/qdrant/blob/master/lib/shard/src/update/points/delete.rs",
  "https://dangvngiang.dev/blog/the-write-path-of-vector-databases-insert-cost-unindexed-data-deletes-and-consistency",
  "https://github.com/qdrant/qdrant/issues/2550"]),
 ("keenable", "provider-links", 20, 10, 496, [
  "https://daviddominguez.dev/learn/en/index-maintenance/tombstoned-vectors-keep-spending-search-budget-until-compaction-runs",
  "https://appscale.blog/en/blog/vector-store-right-to-erasure-deletion-architecture-2026",
  "https://qiagentichandbook.com/terms/compaction",
  "https://singdata.com/trending/vector-db-security-multitenant-kafka-cdc",
  "https://qdrant.tech/documentation/production-operations/predictable-search-latency",
  "https://qdrant.tech/documentation/operations/optimizer"]),
 ("tavily", "provider-links", 20, 20, 2249, [
  "https://agentcostcalculator.com/guides/vector-database-tombstone-compaction-cost",
  "https://www.opsware.co/blog/dsar-deletion-llm-logs",
  "https://medium.com/@navinyp/postgresql-pgvector-at-scale-comparison-to-native-vector-databases-655a03aa4324",
  "https://qdrant.org.cn/documentation/ops-optimization/optimizer",
  "https://singdata.com/trending/vector-db-security-multitenant-kafka-cdc"]),
 ("firecrawl", "provider-links", 20, 20, 6063, [
  "https://qdrant.tech/documentation/faq/qdrant-fundamentals/",
  "https://www.mindmapdigital.ai/blog/vector-db-comparison",
  "https://onidel.com/blog/vector-database-benchmarks-vps",
  "https://github.com/karthikreddy-7/ai-engineering-playbook/blob/main/docs/03-vector-databases/scaling-and-operations.md"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A4", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
