# Implementation-research verification log

Claim verdicts for the implementation research (`docs/2-research/2-R*.md`). This is
separate from `docs/1-specification/02-research/verification-log.md` (which holds the specification's `V<n>` rows):
rows here are `IR-V<n>` and belong to the research agenda `R-IMPL-1…14`.

Basis classes: **measured** (host probe, artifact path given) · **published** (URL + date) ·
**modeled** (arithmetic on published inputs, inputs named).

| ID | Claim | Verdict | Basis | Evidence | Report |
|---|---|---|---|---|---|
| IR-V1 | `web_search_plus(provider="keenable")` caps at 10 results per call | confirmed | measured 2026-12-22 | calibration call, `PROGRESS.md` §3 | PROGRESS |
| IR-V2 | `web_search_plus(mode="research")` fuses a bounded subset of providers rather than querying all configured ones | confirmed | measured 2026-12-22 | result header `providers=exa,tavily` | PROGRESS |
| IR-V3 | `Forgetful but Faithful` (arXiv 2512.12856) claims typed stores and per-item provenance/consent/audit fields | **refuted** — abstract describes MaRS + six forgetting policies + FiFA benchmark only; those terms absent from the abstract page | published 2026-12-22 (`arxiv.org/abs/2512.12856`) | `docs/1-specification/02-research/learning-and-model-runtime.md` §4 corrected | 2-R7 §3.2 |
| IR-V4 | A Q4_K_M GGUF's llama.cpp 1.2.0 resident set is 1.2–1.9× the file (host `token_embd` buffer beside the Metal mapping) | confirmed | measured | 0.8B/2B/4B: 793/1,485/3,000 MiB at 4K vs 508/1,222/2,614 MiB files; `R1-probe.json` | 2-R1 §5 |
| IR-V5 | `footprint(1)` `phys_footprint` can stand in for RSS when sampling resident memory | **refuted** — 260 MiB vs 1,532 MiB RSS on the 2B@8K process (17 %) | measured | `R1-probe.json` footprint run | 2-R1 §5.4 |
| IR-V6 | `LOCAL_PEERTOKEN` is a connect-time peer attestation | **refuted** — token pid follows a forked child writing on the inherited fd, then `EINVAL`; `LOCAL_PEERCRED`/`getpeereid` is the connect-time record | measured | `R11-probe-peer.jsonl`, XNU `uipc_usrreq.c` | 2-R11 §5 |
| IR-V7 | kqueue `EVFILT_VNODE` on a directory reports every content change | **refuted** — create/rename/unlink give one `NOTE_WRITE`; in-place content write and `utimes` give none | measured | `R11-probe-watch*.jsonl` | 2-R11 §5 |
| IR-V8 | `SO_PEERPIDFD` exists since Linux 5.13 | **refuted** — Linux ≥ 6.5 | published | kernel/glibc docs as cited in the report | 2-R11 §3 |
| IR-V9 | `F_BARRIERFSYNC` is unavailable (ENOTSUP) on current APFS | **refuted** — returns 0 in 750/750 samples per size; 432 µs p50 vs 3,805 µs `F_FULLFSYNC` | measured | `R10-probe.json` | 2-R10 §6 |
| IR-V10 | The Homebrew llama.cpp build supports LLGuidance | **refuted** — `%llguidance` aborts ("not enabled"); GBNF only | measured | `R2-probe-commands.md` | 2-R2 §5 |
| IR-V11 | JSON-Schema→GBNF conversion is lossless for the Contract schema | **refuted** — six keywords silently dropped (number ranges, pattern+length, patternProperties, uniqueItems, if/then, closed-by-default additionalProperties) | measured | `R2-probe-conversion.json` | 2-R2 §5 |
| IR-V12 | `ort` 2.0.0-rc.15 defaults to CPU on macOS | **refuted** — default `MaxEfficiency` registers the CoreML EP; `with_auto_device(PreferCPU)` required | measured | `R3-probe-ort.json` | 2-R3 §5 |
| IR-V13 | Hugging Face licence tags can be trusted as the licence of a derivative quantisation | **refuted** — 59.0 % of derivative links with use-restricted parents drop the parent licence; Unsloth hard-codes `apache-2.0` | published + measured HF API | `R14-licences.json` | 2-R14 §5 |
| IR-V14 | Deleting a row (or FTS5 `secure-delete` + `optimize`) removes plaintext from a sqlite store | **refuted** — plaintext remains in the file and WAL; only `VACUUM` + close gave 0 hits | measured | `R7-probe.json` (sqlite 3.53.1) | 2-R7 §6 |
| IR-V15 | An r16 LoRA adapter on a 0.8B hybrid fits §31.6's 20–100 MB band | confirmed — 28.89 MB F32 (7.22 M params, 0.96 %); bf16 14.4 MB; 2B projection ≈115 MB F32 (modeled) | measured | `R9-adapter-size.txt` | 2-R9 §5.1 |
| IR-V16 | Merging (fusing) an adapter into the base preserves its effect | **refuted** — `fuse` produced a 424 MB model scoring 8/30 vs 13/30 for base+adapter (4-bit re-quantisation) | measured | `R9-train-log.txt`, `R9-eval.json` | 2-R9 §5.4 |
| IR-V17 | A LoRA gain on a thinking model measures knowledge | **refuted** — base scored 0/30 valid under the default thinking template and 3/30 with `enable_thinking=false`; the adapter mainly learns to close the trace | measured | `R9-eval.json` | 2-R9 §7 |
| IR-V18 | Grammar-constrained decoding costs nothing per token at 0.8B | **refuted** — the tax lives in **sampler** time: +4.5 (0.8B) / +2.3 (2B) / +5.3 (4B) ms/token on Metal, positive in 18/18 and 15/15 paired runs; `eval time` shows nothing | measured | `closeout/P1-probeB-analysis.json` | 2-R2 §13.1 |
| IR-V19 | 0.8B decodes a schema-valid, non-empty IntentFrame/Contract for ≥99 % of 200 prompts | **refuted** — 11.5 % (IntentFrame, cap 224) and 42.0 % (Contract, cap 320); 89 % / 58.5 % truncated; `finish=length` is the failure mode, not invalid JSON | measured | `closeout/P2-aggregate-0.8B.json` | 2-R2 §13.2, 2-R4 §13 |
| IR-V20 | The IntentFrame grammar is cheaper per prompt than Contract | **not supported at equal headroom** — Contract scored higher only because its cap was larger and its JSON less verbose; whitespace of the pretty grammar costs 1.89× (IF) / 1.66× (Contract) tokens | measured | `closeout/P2-overhead.json` | 2-R2 §13.2 |
| IR-V21 | An ORT embedder and reranker fit the Annex I.6 charges (0.22 / 0.60 GB) | **refuted** — measured peak 0.46 GB (bge-small) and 1.70 GB (bge-reranker int8, 2.8×); EmbeddingGemma-2 Q8 1.48 GB (1.9×); 250k-vocab tokenizer 353–382 MiB (7×) | measured | `closeout/P3-probe.json` | 2-R1 §13 |
| IR-V22 | The CoreML EP speeds up embeddings and reranking on this M1 | **refuted** — bge-small fp32 253 ms vs 181 ms CPU (512 tok); int8 reranker 52.5 s per rerank, peak 5.1 GB; EmbeddingGemma-2 and Qwen3-Embedding fail under CoreML (zero-element input); ORT has no MPS EP | measured | `closeout/P3-probe.json` | 2-R1 §13 |
| IR-V23 | ext4 supports `FICLONE` reflink clones | **refuted** — ext4: `EOPNOTSUPP`; xfs: rc 0 with shared blocks (measured in a loop-mounted image) | measured | `closeout/P4-fsync-xfs-loop.jsonl` | 2-R10 §13 |
| IR-V24 | `RWF_ATOMIC` is usable on current Linux kernels | **refuted** — `EOPNOTSUPP` everywhere tested; `atomic_write_max_bytes=0` on loop/virtio, no `STATX_WRITE_ATOMIC` | measured | `closeout/P4-fsync-*.jsonl` | 2-R10 §13 |
| IR-V25 | `flock` on Linux NFS returns a distinguishing errno | **refuted** — `EAGAIN` on contention exactly as a local fs (no `ENOLCK`/`EOPNOTSUPP`); NFS directory `fsync` is a 0.8 µs no-op and `drop_writes` left the old bytes | measured | `closeout/P4-locks.jsonl` | 2-R10 §13 |
| IR-V26 | musl ships the `SO_PEERPIDFD` header constant | **refuted** — musl 1.2.6 headers lack it; kernel 6.8/6.18/7.0 all support it via the numeric value | measured | `closeout/P4-peer-alpine-6.18.jsonl` | 2-R11 §13 |
| IR-V27 | Static `llama-cpp-2 =0.1.161` costs ≥10.2 MiB in the binary | **confirmed** — 10,730,960 B (10.23 MiB) static, +34,800 B over the Homebrew link set; cold load Metal 0.64–0.81 s, CPU 1.37–1.45 s, first-run Metal compile 10.04 s | measured | `closeout/P1-probe.json` | 2-R3 §13 |
| IR-V28 | inotify reports content writes the way kqueue does not | confirmed — `IN_MODIFY` on append and same-size pwrite (3–5 µs); file watch across atomic replace dies after `IN_IGNORED` | measured | `closeout/P4-inotify-*.jsonl` | 2-R11 §13 |
| IR-V29 | A process kill inside the §24.5 sequence leaves a partial target | **refuted** — 0 partial in 1,600 SIGKILLs; temp leaks = pre-rename kills only | measured | `closeout/P5-crashsim.jsonl` | 2-R10 §13 |
| IR-V30 | Under `dm-flakey` dropped writes the new bytes survive | **refuted** — all steps return 0 and the page cache shows the new data, but the old bytes survive a hard stop; with the temp durable and the rename dropped the target holds V1 plus a stranded temp | measured | `closeout/P4-dmflakey-*.txt` | 2-R10 §13 |
