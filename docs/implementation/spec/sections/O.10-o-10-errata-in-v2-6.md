### O.10 Errata in v2.6 corrected here

1. "Grammar-constrained decoding costs no measurable per token" — withdrawn; see NFR71 and §30.5.
2. "The embedder costs 0.22 GB and the reranker 0.60 GB" (Annex I.6) — the measured peaks are 0.46 GB (small int8) / 1.49 GB (EmbeddingGemma-2) and **1.70 GB**; 250k-vocab tokenizers cost 0.35–0.38 GB.
3. "`max` 4–5 GB" holds only for the 2B composition with a small embedder or the 4B with the reranker off.
4. "ext4 supports reflink clones" — it does not; "`RWF_ATOMIC` is available on 4.12+" — not on any device tested.
5. "`flock` returns `ENOLCK`/`EOPNOTSUPP` on NFS" — it returns `EAGAIN` and behaves like a local lock; refuse by mount type.
6. "`LOCAL_PEERTOKEN` attests the peer at connect" — it does not; pin the peer record at `accept(2)`.
7. "a kqueue directory watch sees content writes" — it does not; and `statvfs(3)` does not exist on macOS.
8. "§9.13" (cross-reference in the watcher text) does not exist in the document — renumbered to §9.3 in this edition.
