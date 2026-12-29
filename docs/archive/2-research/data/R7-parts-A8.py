import json

TS = "2026-12-22T19:12:00Z"
Q = "tantivy delete documents merge policy garbage collection sqlite FTS5 secure_delete vacuum WAL deleted content recoverable"
rows = [
 ("research", "research", 20, 20, 5252, [
  "https://trustless-security.com/blog/sqlite-delete-does-not-erase",
  "https://www.readpipe.org/posts/e68d6b9e-71e3-4688-ba73-81c755899e05",
  "https://www.sqlite.org/forum/forumpost/fb16d28d585af97c?raw=",
  "https://sqlite.org/forum/forumpost/3b069c23f7",
  "https://github.com/quickwit-oss/tantivy/wiki/File-Lifecycle-in-Tantivy-%26-Garbage-Collection",
  "https://github.com/basicmachines-co/basic-memory/issues/2405",
  "https://sqlite.org/forum/info/3b069c23f786e8d724c92954d717f89cec8431cc68d068bb72afe19dd7542b46",
  "https://devblogs.sh/posts/modern-sqlite-secure-delete",
  "https://jamesainslie.dev/blog/sqlite-json5-fts5-secure-delete",
  "https://sqlite.org/bugs/forumpost/737cb495ea",
  "https://sqlite.org/bugs/info/ea229da1bfaa6eaac0d9ca0560b0db49ed8ed3e86ecb3a5462670f2a69981647",
  "https://docs.rs/tantivy/latest/tantivy/indexer/struct.IndexWriter.html",
  "https://dev.to/ikkun1222/sqlite-forensics-why-deleting-rows-doesnt-erase-secrets-fts-free-pages-vacuum-3oh9",
  "https://docs.rs/second-brain-api/latest/src/second_brain_api/store_compaction.rs.html",
  "https://clideck.com/blog/sqlite-deletion-database-pages-wal-backups",
  "https://antonz.org/sqlite-secure-delete",
  "https://github.com/quickwit-oss/tantivy/blob/main/src/indexer/index_writer.rs",
  "https://github.com/quickwit-oss/tantivy/wiki/Life-of-a-Segment",
  "https://github.com/quickwit-oss/tantivy/blob/main/ARCHITECTURE.md",
  "https://github.com/quickwit-oss/tantivy/blob/main/src/indexer/segment_updater.rs"]),
 ("brave", "provider-links", 20, 19, 658, [
  "https://docs.rs/tantivy/latest/tantivy/merge_policy/index.html",
  "https://docs.rs/tantivy/latest/src/tantivy/indexer/log_merge_policy.rs.html",
  "https://www.phoronix.com/news/SQLite-3.42",
  "https://github.com/HeliosSoftware/hfs/pull/3759",
  "https://github.com/freedomofpress/securedrop-client/issues/3844",
  "https://github.com/mnemosyne-oss/mnemosyne/issues/1461"]),
 ("exa", "provider-links", 20, 20, 523, [
  "https://github.com/quickwit-oss/tantivy/issues/552",
  "https://www.scienceopen.com/document_file/053e29bb-90e0-401c-84d7-457de4f8af7d/ScienceOpenPreprint/Pawlaszczyk_SQLite_Recovery_Benchmark_preprint.pdf",
  "https://turso.tech/blog/beyond-fts5",
  "https://github.com/kishanhitk/suniye/pull/235",
  "https://docs.rs/tantivy/latest/src/tantivy/index/index_meta.rs.html",
  "https://github.com/tursodatabase/turso/blob/main/docs/fts.md"]),
 ("parallel", "provider-links", 20, 20, 520, [
  "https://www.sqlite.org/fts5.html",
  "https://sqlite.org/lang_vacuum.html",
  "https://www.sqlite.org/pragma.html",
  "https://www.sqlite.org/wal.html",
  "https://docs.rs/tantivy/latest/tantivy/indexer/struct.LogMergePolicy.html",
  "https://deepwiki.com/quickwit-oss/tantivy/3.5-delete-operations"]),
 ("keenable", "provider-links", 20, 10, 420, [
  "https://github.com/quickwit-oss/tantivy/issues/3186",
  "https://sqlite.org/forum/info/2026-11-15T07:31:18Z",
  "https://sqlite.org/bugs/info/2026-10-22T16:23:31Z",
  "https://sqlite.org/bugs/info/78f60f75473c7dee0b3efb25d0fe3b03531f949cac4a0b3768ae6de751424414",
  "https://github.com/quickwit-inc/tantivy/wiki/Life-of-a-Segment",
  "https://metrics.tursodatabase.github.io"]),
 ("tavily", "provider-links", 20, 20, 170, [
  "https://github.com/mnemosyne-oss/mnemosyne/issues/1413",
  "https://github.com/stablyai/orca/pull/39314",
  "https://sqlite.org/hctree/timeline?r=fts5-secure-delete",
  "https://cstsolution.com/blog/keeping-an-index-fresh",
  "https://devblogs.sh/posts/modern-sqlite-delete-limit"]),
 ("firecrawl", "provider-links", 20, 20, 296, [
  "https://twilldb.com/docs/erasure",
  "https://docs.tessaridb.com/query-language/writing-safely",
  "https://github.com/quickwit-oss/tantivy/issues/617"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A8", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A8", "query": "tantivy delete term merge policy garbage collect segments sqlite fts5 secure_delete",
                  "provider": "donsetch", "mode": "intent=code", "count": 12, "returned": 12, "elapsed_ms": None,
                  "error": None, "urls": ["https://github.com/quickwit-oss/tantivy/wiki/Life-of-a-Segment",
                                          "https://github.com/quickwit-oss/tantivy/blob/main/ARCHITECTURE.md",
                                          "https://turso.tech/blog/beyond-fts5",
                                          "https://github.com/quickwit-oss/tantivy/issues/3186",
                                          "https://github.com/HeliosSoftware/hfs/issues/3666"],
                  "urls_recorded": "head-5 of 12", "underfilled": False}))
