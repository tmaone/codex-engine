import json

TS = "2026-12-22T19:10:00Z"
Q = "cryptographic erasure crypto-shredding key deletion GDPR verifiable deletion receipt Merkle append-only transparency log"
rows = [
 ("research", "research", 20, 20, 5164, [
  "https://dekimu.com/proof-of-forgetting",
  "https://verifiabledelete.dev/",
  "https://www.tdcommons.org/dpubs_series/14179/",
  "https://soatok.blog/2024/11/21/key-transparency-and-the-right-to-be-forgotten/",
  "https://dev.to/starksood/solving-the-erasure-receipt-trilemma-in-ai-memory-and-rag-2clh",
  "https://eprint.iacr.org/2026/1109",
  "https://medium.com/@veritaschain/append-only-is-the-easy-part-e25820208213",
  "https://burnledger.io/",
  "https://dev.to/veritaschain/how-i-solved-the-unsolvable-gdpr-mifid-ii-paradox-with-crypto-shredding-2k61",
  "https://github.com/ephemeral-social/verifiable-delete",
  "https://sparcle.app/trust/cryptographic-erasure/",
  "https://zombiedelete.com/",
  "https://docs.tryengrave.com/compliance/gdpr/",
  "https://veritaschain.org/blog/posts/2026-01-18-crypto-shredding-gdpr-mifid-ii-reconciliation/",
  "https://www.deleteceipt.org/",
  "https://dekimu.com/blog/proof-of-forgetting-verifiable-gdpr-erasure",
  "https://github.com/dekimuhq/forget",
  "https://relay.nuvoralabs.com/articles/crypto-shredding-right-to-erasure/",
  "https://www.getpleach.com/docs/compliance/gdpr-erasure",
  "https://tethesis.com/crypto-shred/"]),
 ("brave", "provider-links", 20, 20, 244, [
  "https://www.xraph.com/research/crypto-erasure-hash-chains",
  "https://granit-fx.dev/dotnet/compliance/crypto-shredding/",
  "https://dthink.ai/blog/gdpr-hard-delete-agent-memory/",
  "https://nhimg.org/crypto-shredding-guide",
  "https://dev.to/norbertrosenwinkel/you-cant-delete-an-event-gdpr-says-you-must-crypto-shredding-is-the-truce-26ak",
  "https://tryengrave.com/docs/compliance/gdpr/"]),
 ("exa", "provider-links", 20, 20, 443, [
  "https://www.tdcommons.org/cgi/viewcontent.cgi?article=12189&context=dpubs_series",
  "https://doi.org/10.5281/zenodo.21687732",
  "https://burnledger.io/addendum/verifiable-deletion-addendum.md",
  "https://wai.transaction.science/extensions/data-deletion/",
  "https://heretics.dev/research/05-integrity-and-erasure-in-one-ledger/article.html",
  "https://doi.org/10.5281/zenodo.24700241"]),
 ("parallel", "provider-links", 20, 20, 689, [
  "https://www.rfc-editor.org/rfc/rfc9162.html",
  "https://www.mongodb.com/docs/manual/core/csfle/tutorials/right-to-erasure",
  "https://www.cratis.io/concepts/event-sourcing-gdpr",
  "https://github.com/Paqads/crypto-shred-engine",
  "https://dixon.cx/blog/delete-one-persons-data-from-append-only-event-log.html",
  "https://technology.a-sit.at/en/publications/privacy-preserving-verifiable-data-audits/privacy-preserving-verifiable-data-audits.pdf"]),
 ("keenable", "provider-links", 20, 10, 616, [
  "https://ietf.org/archive/id/draft-smekhov-mnemoward-scitt-00.html",
  "https://github.com/attestari/attestari/blob/main/auditor/gdpr-article-17.md",
  "https://eprint.iacr.org/2026/1109",
  "https://dekimu.com/blog/proof-of-forgetting-verifiable-gdpr-erasure",
  "https://github.com/Paqads/crypto-shred-engine",
  "https://github.com/ephemeral-social/verifiable-delete"]),
 ("tavily", "provider-links", 20, 20, 167, [
  "https://github.com/logsiegel/logsiegel",
  "https://www.encryptionconsulting.com/introduction-to-crypto-shredding",
  "https://ingenire.com/blog/crypto-shredding-patterns-s3-elasticsearch-data-lakes",
  "https://www.finextra.com/blogposting/32336/the-delete-button-that-isnt-reconciling-gdpr-erasure-with-the-worm-mandates-banks-cant-turn-off",
  "https://medium.com/@przemyslaw.rafal.jez/crypto-shredding-is-not-a-gdpr-delete-button-1618c0e8ca1f"]),
 ("firecrawl", "provider-links", 20, 20, 23273, [
  "https://en.wikipedia.org/wiki/Crypto-shredding",
  "https://dresscode.renttherunway.com/blog/crypto-shredding",
  "https://www.ietf.org/archive/id/draft-kamimura-scitt-vcp-07.html",
  "https://www.conduktor.io/glossary/crypto-shredding-for-kafka"]),
]
for prov, mode, count, ret, ms, urls in rows:
    print(json.dumps({"ts": TS, "item": "R-IMPL-7", "angle": "A6", "query": Q, "provider": prov,
                      "mode": mode, "count": count, "returned": ret, "elapsed_ms": ms,
                      "error": None, "urls": urls,
                      "urls_recorded": ("head-%d of %d" % (len(urls), ret)) if len(urls) < ret else "all"}))
