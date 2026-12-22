# Implementation-research verification log

Claim verdicts for the implementation research (`docs/20-implementation/research/20-R*.md`). This is
separate from `docs/02-research/verification-log.md` (which holds the specification's `V<n>` rows):
rows here are `IR-V<n>` and belong to the research agenda `R-IMPL-1…14`.

Basis classes: **measured** (host probe, artifact path given) · **published** (URL + date) ·
**modeled** (arithmetic on published inputs, inputs named).

| ID | Claim | Verdict | Basis | Evidence | Report |
|---|---|---|---|---|---|
| IR-V1 | `web_search_plus(provider="keenable")` caps at 10 results per call | confirmed | measured 2026-12-22 | calibration call, `research/PROGRESS.md` §3 | PROGRESS |
| IR-V2 | `web_search_plus(mode="research")` fuses a bounded subset of providers rather than querying all configured ones | confirmed | measured 2026-12-22 | result header `providers=exa,tavily` | PROGRESS |
| IR-V3 | `Forgetful but Faithful` (arXiv 2512.12856) claims typed stores and per-item provenance/consent/audit fields | **refuted** — abstract describes MaRS + six forgetting policies + FiFA benchmark only; those terms absent from the abstract page | published 2026-12-22 (`arxiv.org/abs/2512.12856`) | `docs/02-research/learning-and-model-runtime.md` §4 corrected | 20-R7 §3.2 |
| IR-V4 | A Q4_K_M GGUF's llama.cpp 1.2.0 resident set is 1.2–1.9× the file (host `token_embd` buffer beside the Metal mapping) | confirmed | measured | 0.8B/2B/4B: 793/1,485/3,000 MiB at 4K vs 508/1,222/2,614 MiB files; `R1-probe.json` | 20-R1 §5 |
| IR-V5 | `footprint(1)` `phys_footprint` can stand in for RSS when sampling resident memory | **refuted** — 260 MiB vs 1,532 MiB RSS on the 2B@8K process (17 %) | measured | `R1-probe.json` footprint run | 20-R1 §5.4 |
| IR-V6 | `LOCAL_PEERTOKEN` is a connect-time peer attestation | **refuted** — token pid follows a forked child writing on the inherited fd, then `EINVAL`; `LOCAL_PEERCRED`/`getpeereid` is the connect-time record | measured | `R11-probe-peer.jsonl`, XNU `uipc_usrreq.c` | 20-R11 §5 |
| IR-V7 | kqueue `EVFILT_VNODE` on a directory reports every content change | **refuted** — create/rename/unlink give one `NOTE_WRITE`; in-place content write and `utimes` give none | measured | `R11-probe-watch*.jsonl` | 20-R11 §5 |
| IR-V8 | `SO_PEERPIDFD` exists since Linux 5.13 | **refuted** — Linux ≥ 6.5 | published | kernel/glibc docs as cited in the report | 20-R11 §3 |
| IR-V9 | `F_BARRIERFSYNC` is unavailable (ENOTSUP) on current APFS | **refuted** — returns 0 in 750/750 samples per size; 432 µs p50 vs 3,805 µs `F_FULLFSYNC` | measured | `R10-probe.json` | 20-R10 §6 |
| IR-V10 | The Homebrew llama.cpp build supports LLGuidance | **refuted** — `%llguidance` aborts ("not enabled"); GBNF only | measured | `R2-probe-commands.md` | 20-R2 §5 |
| IR-V11 | JSON-Schema→GBNF conversion is lossless for the Contract schema | **refuted** — six keywords silently dropped (number ranges, pattern+length, patternProperties, uniqueItems, if/then, closed-by-default additionalProperties) | measured | `R2-probe-conversion.json` | 20-R2 §5 |
| IR-V12 | `ort` 2.0.0-rc.15 defaults to CPU on macOS | **refuted** — default `MaxEfficiency` registers the CoreML EP; `with_auto_device(PreferCPU)` required | measured | `R3-probe-ort.json` | 20-R3 §5 |
| IR-V13 | Hugging Face licence tags can be trusted as the licence of a derivative quantisation | **refuted** — 59.0 % of derivative links with use-restricted parents drop the parent licence; Unsloth hard-codes `apache-2.0` | published + measured HF API | `R14-licences.json` | 20-R14 §5 |
| IR-V14 | Deleting a row (or FTS5 `secure-delete` + `optimize`) removes plaintext from a sqlite store | **refuted** — plaintext remains in the file and WAL; only `VACUUM` + close gave 0 hits | measured | `R7-probe.json` (sqlite 3.53.1) | 20-R7 §6 |
| IR-V15 | An r16 LoRA adapter on a 0.8B hybrid fits §31.6's 20–100 MB band | confirmed — 28.89 MB F32 (7.22 M params, 0.96 %); bf16 14.4 MB; 2B projection ≈115 MB F32 (modeled) | measured | `R9-adapter-size.txt` | 20-R9 §5.1 |
| IR-V16 | Merging (fusing) an adapter into the base preserves its effect | **refuted** — `fuse` produced a 424 MB model scoring 8/30 vs 13/30 for base+adapter (4-bit re-quantisation) | measured | `R9-train-log.txt`, `R9-eval.json` | 20-R9 §5.4 |
| IR-V17 | A LoRA gain on a thinking model measures knowledge | **refuted** — base scored 0/30 valid under the default thinking template and 3/30 with `enable_thinking=false`; the adapter mainly learns to close the trace | measured | `R9-eval.json` | 20-R9 §7 |
