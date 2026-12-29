### I.3 Footprint arithmetic

| Item | Size | Basis |
|---|---|---|
| 1-bit vector tier, 300k × 768 | 28.8 MB | 96 B/vector (V48) |
| int8 archive tier (optional), same | 230 MB | 768 B/vector |
| tantivy index, 300k short docs | ~60–120 MB | measured at M2 |
| path dictionary, 300k paths | ~15 MB | 50 B/path |
| embedding model (jina code q) | ≈ 162 MB on disk | V22 |
| reranker (optional) | ≈ 1.1 GB fp32 | V22 |
| idle private RSS | ≤ 60 MB | mmapped index pages excluded |
| snapshot store | ≤ 200 MB, LRU | configurable |
