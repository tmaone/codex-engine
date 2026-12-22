# 20-R14 — Licence and distribution audit of model assets, and manifest signature policy (`R-IMPL-14`)

| Field | Value |
|---|---|
| Item | `R-IMPL-14` → `20-R14` |
| Roadmap § | `docs/20-implementation/20-codex-engine-implementation-research.md` §6 row R-IMPL-14; §5 rounds 20-17 (licence-gated fetcher, manifest fields) and 20-20 (packaging, self-update) |
| Feeds | 20-17 (fetcher licence gate, manifest schema, snapshot licence record); 20-20 (packaging, release signing, self-update) |
| Date | 2026-12-22 |
| Status | complete |
| Evidence grade | strong for licence tags, gated flags, revisions and sha256 (host measurement: 45 HF API pulls + 13 search lists, primary licence/card reads); moderate for obligations (document reading, not legal advice); strong for the metadata-gap finding (primary paper + measurement) |
| Fan-out | providers used: 8 (research-fused, brave, exa, parallel, keenable, tavily, firecrawl, donsetch) · queries: 18 · calls: 62 · results: 673 · unique URLs: 473 · pages read: 32 distinct (31 read, 1 auth wall) |
| Host probes | 58 HF API calls (45 model pulls with `?blobs=true`, 13 search lists); 0 downloads of weights; 1 gated README refused HTTP 401 |

## 1. Verdict

Every model the spec names is licensable for the engine's purposes, but the assets split into three regimes that change packaging, not eligibility: permissive (Apache-2.0/MIT — Qwen3.5, Qwen3, Gemma 4, EmbeddingGemma-2, bge, jina-code, jina-reranker-v1-turbo, MiniLM, nomic, arctic-embed, Qwen3-Embedding, Qwen3-Reranker, ModernBERT rerankers); **Gemma Terms of Use** (Gemma 3, EmbeddingGemma-300M — gated `manual`, pass-through use restrictions, remote-restriction clause); and **Llama 3.2 Community Licence** (700M-MAU clause, "Built with Llama" notice, derivative naming, gated `manual`). Two candidates are **CC-BY-NC-4.0** (jina-embeddings-v3, jina-reranker-v2/v3): they stay in the pool per §3.3, ship only as gated optional installs and must be refused by policy in a commercial use context unless the user holds a Jina licence. The evidence also shows that Hugging Face licence tags are not a trust root: 59.0% of derivative links with use-restricted parents drop the parent's licence, Unsloth's card tool hard-codes `apache-2.0`, one candidate (arctic-embed-xs) has no tag although its README says Apache-2, and almost no repo ships a `LICENSE` file. **Decision:** the engine bundles no model weights in the app; the manifest must carry the canonical licence id, the inherited-from chain and a hash of the licence text, the fetcher must gate on use, and the release manifest must be signed (minisign Ed25519, offline key, embedded public key) with per-file sha256 verified at fetch and load. Confidence: high on licences and gating; moderate on the precise legal reading of pass-through obligations.

## 2. The research question

### 2.1 As posed by the roadmap

> **Licence/distribution audit** of every asset candidate (Qwen3.5, Gemma 4, EmbeddingGemma-2, rerankers) + manifest signature policy — which assets can ship, and under what terms.

### 2.2 What the question involves

| Sub-question | What answers it | Decision it moves |
|---|---|---|
| `Q14.a` What licence actually governs each candidate, and is the card tag right? | licence text + card README + HF API licence tag, revision, sha | manifest `licence` value; audit table |
| `Q14.b` What obligations attach (attribution, notice, naming, pass-through use restrictions, gating)? | primary licence texts (Apache-2.0, MIT, Gemma ToU, Llama 3.2, CC-BY-NC-4.0) | licence gate; NOTICE packaging; 20-17 fetcher |
| `Q14.c` Does GGUF/ONNX/quantised or fine-tuned redistribution change the licence? | licence texts; redistributor cards; arXiv 2605.24383 | whether derivative tags can be trusted; parent resolution |
| `Q14.d` What do HF metadata and gating guarantee (`license: other`, `gated: manual`, commit hash)? | HF docs; paper; measured API flags | manifest fields; `ensure` consent flow |
| `Q14.e` What is the packaging consequence under §3.3? | bundled / optional / separate process / purchase table | 20-20 packaging; D135 |
| `Q14.f` What is signed, by whom, with what, and how verified at fetch, load and offline? | minisign, Sigstore/Cosign, TUF, SLSA, in-toto primary docs | manifest signing policy; NFR66; R236 |
| `Q14.g` Are runtime libraries and their notices in scope? | ONNX Runtime and llama.cpp licences and third-party notices | app bundle contents; 20-20 |
| `Q14.h` Do export-control or jurisdiction notices attach to weights? | EAR/ECCN 4E091, BIS framework, licence texts | manifest notice; `ensure` print; no legal gate |

### 2.3 Scope

In scope: the §26.8/§30.2 candidate set (Qwen3.5, Qwen3, Gemma 4, Gemma 3, Llama 3.2, EmbeddingGemma-300M/2, bge, Qwen3-Embedding/Reranker, MiniLM, nomic, arctic-embed, jina, ModernBERT rerankers, GGUF redistributors, ONNX Runtime, llama.cpp) and the signing policy. Out of scope: the engine's own application licence (dual MIT/Apache-2.0, repo README; compatible with both runtime licences), training-data licences, legal advice, and any download of weights (per protocol, no weights fetched).

## 3. Background

### 3.1 What the specification commits to

- **§3.3, D68, R105** — the standing policy: nothing is excluded for its licence; licence is a column; a non-permissive item is recorded with what it forbids, what it obliges and a chosen mitigation; unknown stays visible and optional; only *bundled* distribution compatibility is hard.
- **§30.2** — manifest carries `id`, `role`, `family`, `revision` (commit hash, not branch), `quant`, `dims`, `licence`, `runtime`, `params`, per-file `sha256` and `bytes`, `source.url`, `eval`. `licence = "Apache-2.0"` is the example.
- **§30.3** — content-addressed `blobs/sha256/<hex>`, `snapshots/<asset-id>/manifest.toml`, `refs/<role>`, `assets.db` with `licence`.
- **§30.4** — pinned by default; explicit egress with size, licence and source printed before consent; `--offline` forbids network; size and sha256 checked on download and on every load; mismatch = `E_MODEL_VERIFY` + quarantine; licence and NOTICE stored in the snapshot and shown on first use; an asset whose licence forbids the requested use is refused by policy.
- **§30.10, NFR66, R236** — untrusted model bytes; only ONNX/GGUF; HTTPS pinned hosts; manifest verification test.
- **D134–D140** — D135 engine-owned cache with manifests and verification; D140 `ort` + llama.cpp pinned versions. **No spec passage yet defines a manifest signature** — this report fills that gap.
- Roadmap **20-17** requires the fetcher "licence-gated"; **20-20** covers packaging and `self-update`.

### 3.2 State of the field

- Gemma 4 (2026-04-02) moved to **Apache-2.0**; Google's Gemma 4 licence page is the Apache 2.0 text with no added policy (read 2026-12-22). The **Gemma Terms of Use** (last modified 2026-04-01) still govern the models in its Appendix (Gemma 1–3, EmbeddingGemma-300M): §3.1 requires passing the §3.2 use restrictions into enforceable downstream terms and giving notice to subsequent users; §3.2 incorporates the Prohibited Use Policy (last modified 2024-02-21) and reserves Google's right to restrict usage "remotely or otherwise"; §4.5 requires deletion on termination; §4.2 grants no trademark rights (gemma.ai/resources/terms, read 2026-12-22).
- Llama 3.2 Community Licence (release date 2024-09-25): §2 700M-MAU threshold tied to the release date; attribution notice in a `Notice` file; prominent "Built with Llama"; "include 'Llama' at the beginning of any such AI model name"; Acceptable Use Policy by reference; trade-compliance laws; termination deletes copies (meta-llama licence, read 2026-12-22).
- Qwen3.5 (2026-02-28/03-02) and Qwen3 carry **Apache-2.0** with a real `LICENSE` file (Copyright 2026 Alibaba Cloud). Qwen3-Embedding/Reranker 0.6B are Apache-2.0 by tag (no LICENSE file). EmbeddingGemma-2 (2026-09-14 per round-12; repo updated 2026-10-28) is Apache-2.0 linking the Gemma 4 licence.
- Metadata is unreliable downstream: arXiv 2605.24383 ("Who Writes the License?", read 2026-12-22) analyses 2.1M models and 188,434 parent–child links: 59.0% of children of use-restricted parents do not declare the parent's licence; Unsloth hard-codes `apache-2.0`; TRL writes `licence` (unrecognised) so the field is lost; only gguf-my-repo/mlx copy all three fields.
- Supply chain: Sigstore Cosign (keyless OIDC/Fulcio/Rekor; TUF-distributed root; offline bundle verification); TUF spec (offline root keys, thresholds, key rotation, rollback/freeze checks, consistent snapshots); SLSA v1.1 build track; in-toto attestations; minisign (Ed25519 detached signatures, `.minisig`). HF supports commit signatures and revision pinning, but HF does not sign model weight bytes on the author's behalf; the LFS sha256 is host metadata.
- Export: BIS AI Diffusion framework (2025-01-15) did not control open-weight models; 15 CFR part 734 (2026 edition) contains an AI model-weights FDP rule; ECCN 4E091 and licence exception §740.27 exist for advanced AI weights. This is a regulatory layer independent of the licence.

## 4. Fan-out method and yield

| Provider | Calls | Results | Unique URLs | Failures | Median latency |
|---|---|---|---|---|---|
| research-fused (`mode=research`) | 9 | 100 | — | 0 | 6,852 ms |
| brave | 9 | 100 | — | 0 | 264 ms |
| exa | 8 | 90 | — | 0 | 716 ms |
| parallel | 9 | 100 | — | 0 | 598 ms |
| keenable | 8 | 80 | — | 0 | 476 ms |
| tavily | 8 | 90 | — | 0 | 789 ms |
| firecrawl | 2 | 25 | — | 0 | 8,757 ms |
| donsetch | 9 | 88 | — | 0 | 1,000 ms |
| **Total** | **62** | **673** | **473** | **0** | — |

Angles (queries): A1 Qwen3.5 Apache-2.0 card/licence; A2 Gemma 4 Apache-2.0 vs Gemma ToU/PUP; A3 Llama 3.2 Community Licence 700M MAU/naming; A4 bge/jina/EmbeddingGemma licences; A5 GGUF quantisation licence inheritance (bartowski/unsloth); A6 minisign/Sigstore/TUF/SLSA/in-toto; A7 ONNX Runtime + llama.cpp licences/notices; A8 HF metadata `license: other`, `license_name`, gating, export; A9 export control/jurisdiction notices. A9 ran research + brave + parallel + donsetch only (no exa/keenable/tavily); A1–A8 ran all six each. Firecrawl worked in this session (15+10 results), contrary to the brief's expectation of no key — recorded as measured, not retried. Fallbacks: `embeddinggemma-300m` README was an auth wall (HTTP 401, gated); relied on HF API + gated docs + mirrors. Field thinness: the *licence* field is not thin; the *signature* field for model assets is thin (no upstream model-byte signing standard; Sigstore/TUF are artefact-release practice). 58 HF API calls are recorded under `R14-hf-*.json`.

## 5. Findings

### 5.1 `Q14.a`/`Q14.b`/`Q14.e` — master licence and distribution table

All rows are HF API measured 2026-12-22 (`R14-hf-*.json`) unless a source is given. "Source" = primary licence/card read on 2026-12-22. Verdict answers the roadmap: can it ship in the engine-owned store, and how.

| Asset (repo) | Family / params / format | Licence (source) | Obligations | Gated | Verdict for store | Manifest `licence` | Mitigation |
|---|---|---|---|---|---|---|---|
| Qwen3.5-0.8B/2B/4B/9B (`Qwen/Qwen3.5-*`) | Qwen3.5 0.8–9B; safetensors (GGUF Q4_K_M 532.5 MB unsloth, 579.6 MB bartowski + sha pinned) | Apache-2.0 (repo `LICENSE`, read) | attribution, licence copy, state changes; patent grant | no | **optional install**; not in app bundle | `Apache-2.0` | keep LICENSE/NOTICE in snapshot; show before consent |
| Qwen3-0.6B/1.7B | Qwen3 0.6–1.7B; safetensors | Apache-2.0 (repo `LICENSE`) | attribution, notice | no | optional install (CPU fallback) | `Apache-2.0` | as above |
| Gemma 4 E2B/E4B/12B-it (`google/gemma-4-*`) | Gemma 4 2–12B; safetensors (GGUF unsloth) | Apache-2.0 (card → gemma_4_license = plain Apache text) | attribution, notice; no trademark; PUP published as intended-use, not licence text | no | **optional install** | `Apache-2.0` | include PUP pointer as a note, not a gate |
| Gemma 3 270M/1B-it | Gemma 3 270M–1B | Gemma Terms of Use (tag `gemma`) | pass-through §3.2 use restrictions in enforceable downstream terms + notice; PUP; remote-restriction clause; deletion on termination; no trademark | **manual** | not bundled; gated optional only; obsolete | `Gemma-Terms-of-Use` | user must accept on HF; snapshot ToU text + PUP; licence gate |
| Llama 3.2 1B/3B-Instruct (+ bartowski GGUF) | Llama 3.2 1–3B; safetensors/GGUF | Llama 3.2 Community Licence (`LICENSE.txt`, read) | Notice file text; "Built with Llama"; derivative names include "Llama" at beginning; AUP; >700M MAU needs Meta licence; trade-compliance; deletion on termination | **manual** upstream; bartowski derivative ungated | not bundled; optional only with user's own acceptance | `Llama-3.2-Community` | gate prints terms + MAU/naming; snapshot `LICENSE.txt` |
| EmbeddingGemma-300M | 300M; safetensors; ONNX/GGUF derivatives | Gemma Terms of Use (tag `gemma`; gated) | same Gemma ToU set; gated acceptance per account | **manual** | gated optional; not a default | `Gemma-Terms-of-Use` | prefer EmbeddingGemma-2; else gate |
| EmbeddingGemma-2 (+ onnx-community ONNX) | 270M text/740M total; safetensors/ONNX q (495 KB + 313.7 MB data) | Apache-2.0 (card → gemma_4_license; tag) | attribution, notice | no | **optional install** (max-tier embedder) | `Apache-2.0` | snapshot licence text + parent revision |
| bge-small-en-v1.5 / bge-m3 / bge-reranker-base | 33M–0.6B; ONNX/safetensors | MIT (README "MIT License"; tags) | copyright + permission notice | no | optional install | `MIT` | NOTICE |
| bge-reranker-v2-m3 | 0.6B; safetensors/ONNX-int8 | Apache-2.0 (tag) | attribution, notice | no | optional install (max reranker) | `Apache-2.0` | snapshot licence URL |
| Qwen3-Embedding-0.6B / Qwen3-Reranker-0.6B | 0.6B; safetensors; ONNX third-party | Apache-2.0 (tag) | attribution, notice | no | optional install; ONNX export owned by us | `Apache-2.0` | record parent revision; the third-party ONNX repo has no tag |
| all-MiniLM-L6-v2; ms-marco-MiniLM-L6-v2 | 22M; ONNX/safetensors | Apache-2.0 (tag) | attribution, notice | no | optional install | `Apache-2.0` | — |
| nomic-embed-text-v1.5 | 137M; ONNX q8 | Apache-2.0 (tag) | attribution, notice | no | optional install | `Apache-2.0` | — |
| snowflake-arctic-embed-xs/s/m/m-v2.0 | 33–305M; ONNX/safetensors | Apache-2.0 (README "Arctic is licensed under the Apache-2"; **xs has no tag and no LICENSE file**) | attribution, notice | no | optional install; record licence from README not tag | `Apache-2.0` (+ note tag missing) | licence text URL + hash |
| jina-embeddings-v2-base-code | 137M; ONNX int8 161.9 MB (sha pinned) | Apache-2.0 (tag) | attribution, notice | no | optional install (standard embedder) | `Apache-2.0` | — |
| jina-embeddings-v3 | 570M; safetensors | **CC-BY-NC-4.0** (tag) | attribution; non-commercial only | no | optional install with non-commercial gate; not in commercial default | `CC-BY-NC-4.0` | use-context gate; purchase Jina licence for commercial |
| jina-reranker-v1-turbo-en | 37M; ONNX int8 38.3 MB | Apache-2.0 (tag) | attribution, notice | no | optional install (standard reranker) | `Apache-2.0` | — |
| jina-reranker-v2-base-multilingual; jina-reranker-v3 | 278M/0.6B; safetensors | **CC-BY-NC-4.0** (README: research/evaluation; commercial via Jina APIs) | attribution; non-commercial only | no | optional install with non-commercial gate; purchase path | `CC-BY-NC-4.0` | use-context gate; if commercial, refuse by policy until licensed |
| gte-reranker-modernbert-base; ModernBERT-base | 149M; safetensors | Apache-2.0 (tag) | attribution, notice | no | optional install / base only | `Apache-2.0` | — |
| GGUF redistributors (unsloth, bartowski) | GGUF; per-file sha256 pinned | inherits parent (Qwen3.5 Apache-2.0; Gemma 4 Apache-2.0; Llama 3.2 community) | parent obligations flow; **do not trust the derivative tag** | no (derivative may be ungated even when parent gated) | optional install; parent licence recorded | parent id | store `derived_from` + parent revision; verify parent licence |
| ONNX Runtime (`ort`) | native library | MIT (repo `LICENSE`) | MIT notice in all copies; ThirdPartyNotices.txt (ggml MIT, onnx-tensorrt MIT, LGPL notice) | n/a | **bundled in app binary** | `MIT` | ship THIRD_PARTY_NOTICES; pin exact version |
| llama.cpp / ggml | native library | MIT (repo `LICENSE`) | MIT notice | n/a | **bundled in app binary** | `MIT` | ship notices; pin version |

### 5.2 `Q14.c` — quantisation, derivatives and the licence-tag trap

The licence travels with the weights (Apache-2.0 §4 and MIT condition apply to redistributed copies; Gemma ToU §3.1 and Llama §1.b attach to "Model Derivatives"). The practical finding is that derivative repositories frequently declare the wrong thing: arXiv 2605.24383 measures 59.0% of 188,434 declared parent–child links whose parent has use restrictions as not declaring the parent's licence; Unsloth's card tool hard-codes `apache-2.0` (paper §IV-B, verified against code lines) and the conversion tools `gguf-my-repo`, `mlx-my-repo` and `mlx-lm` copy all three license fields of the parent; only those preserve it. For our candidates the `apache-2.0` on `unsloth/Qwen3.5-*-GGUF` and `unsloth/gemma-4-E2B-it-GGUF` happens to match the parent, but the rule must be: **resolve licence from the declared parent chain, then require the manifest to state `derived_from` and the parent's licence**. `bartowski/Llama-3.2-1B-Instruct-GGUF` is ungated while `meta-llama/Llama-3.2-1B-Instruct` is `gated: manual` — gating is a per-repo access control, never a licence signal. Qwen3.5-9B / Qwen3-0.6B carry `LICENSE`; most repos (bge, nomic, arctic, jina, Qwen3-Embedding, MiniLM, unsloth, bartowski) have no `LICENSE` file at all, so "store the licence and NOTICE file in the snapshot" (§30.4) needs a fallback: snapshot the canonical text (from the URL in the card/tag list) plus its sha256.

### 5.3 `Q14.d` — what HF metadata and gating guarantee

Measured on 45 candidate repos: 43 carry a `license` tag, 2 do not (`Snowflake/snowflake-arctic-embed-xs`, `onnx-community/Qwen3-Embedding-0.6B-ONNX`), 0 use `license: other` among our candidates, 5 are gated (`google/embeddinggemma-300m`, `google/gemma-3-1b-it`, `google/gemma-3-270m`, `meta-llama/Llama-3.2-1B-Instruct`, `meta-llama/Llama-3.2-3B-Instruct`), all `manual`. `license: other` is a pointer, not a licence: the text lives in `license_name`/`license_link` or a `LICENSE` file (HF model-cards docs; repositories-licenses: "In case of `license: other` please add the license's text to a `LICENSE` file… and set a name for it in `license_name`"). `gated` is off by default, set per repository, may be automatic or manual, and supports `extra_gated_eu_disallowed` (HF models-gated docs) — a jurisdictional control that must be honoured, not re-implemented. HF exposes a repo commit `sha` and per-file `lfs.sha256` in the API; these are **host metadata**, useful as pinning and cross-check inputs but not an author signature over the bytes. HF does support commit signatures and malware scanning (HF security docs), which authenticate the *git commit*, not the *LFS blob* independently of the server.

### 5.4 `Q14.f` — manifest signing policy (recommendation)

The spec has sha256 per file and pinned revisions but no signature. Recommendation, in layers:

| Layer | What is signed | By whom / with what | Verified |
|---|---|---|---|
| **L1 file integrity** | each blob's sha256 + byte size in `manifest.toml` | engine release (computed at audit/pin time) | fetch: full sha256 + size before rename into `blobs/`; load: full hash by default, first/last-MiB fast path only when mtime/inode unchanged (§30.4); mismatch → `E_MODEL_VERIFY`, quarantine |
| **L2 manifest authenticity** | the canonical bytes of the release manifest (`release-manifest.json`: version, date, every asset id, revision, file list+sha256, licence id + licence-text sha256, source URL) and each snapshot manifest | maintainer **offline Ed25519 key**, detached `.minisig` (minisign format); public key **embedded in the binary**; optional second key per release channel | before a manifest is read (daemon start and `refs/` flip): verify detached signature with embedded key; unsigned or bad signature → refuse, `E_MODEL_VERIFY` |
| **L3 update/rollback** | monotonic `manifest_version` + `expires` (TUF semantics borrowed, not TUF server) | signer of L2 | reject version rollback or expired manifest when online; in `--offline` accept a stored manifest within its expiry; key rotation only via a new manifest signed by **both** old and new keys and a `not_before`/`not_after` key list in the binary |
| **L4 optional provenance** | app release artefacts (binary, `.app`, Linux packages) | Sigstore Cosign keyless (OIDC) for CI-built binaries; SLSA v1.1 build provenance / in-toto attestation attached to the release; Cosign bundle is verified offline from the attached bundle, with the Sigstore TUF root shipped in the bundle | `codex self-update` verifies the release artifact signature and provenance before replacing the binary |

Why minisign rather than TUF/Cosign for the model-plane manifest: one small static signature tool, Ed25519, no network or transparency-log dependency, verifiable in `--offline` with a 32-byte key compiled in; Cosign/TUF bring a service or a metadata tree that the engine does not need for a cache it can always re-fetch. Use Sigstore for the *app* release (CI identity) and borrow TUF's rollback/freeze/rotation rules for the manifest version. No model bytes are signed by the upstream; L1 binding to our audited sha256 is the trust root, and an L2 signature over the manifest binds the whole audited set. `minisign` note: newer `minisign2` keys are not verifiable by ≤0.12, so pin the minisign key type to Ed25519 (classic) in the manifest spec.

### 5.5 `Q14.e` — distribution decision table

| Layer | Decision | Basis |
|---|---|---|
| Application binary | **bundled**: engine (MIT/Apache-2.0), `ort`/ONNX Runtime (MIT + ThirdPartyNotices), llama.cpp/ggml (MIT) | MIT/Apache compatible; notices shipped in `THIRD_PARTY_NOTICES` |
| Model weights (all) | **not bundled in the binary/app**; **optional install** via `codex models ensure <role>`; export/import archive for offline machines | §30.4 explicit egress; keeps app licence permissive |
| Permissive weights (Apache/MIT) | optional install; can be pre-seeded in an offline kit distributed by us if LICENSE/NOTICE retained | Apache §4 / MIT notice |
| Gemma ToU weights (Gemma 3, EmbeddingGemma-300M) | **separate, gated optional install**; user accepts on HF; snapshot ToU + PUP; licence gate | §3.1 pass-through; `gated: manual` |
| Llama 3.2 weights | gated optional install; user accepts; manifest records notice/naming/AUP and MAU clause; any derivative we redistribute must start with "Llama" and carry "Built with Llama" | Llama 3.2 licence |
| CC-BY-NC-4.0 weights | optional install **with use-context gate**; refused by policy in commercial context without a Jina licence (**purchase** path, §30.4); never bundled | CC-BY-NC-4.0; §3.3 mitigation "optional install", "purchase" |
| User LoRA adapters | optional install; local key signs provenance; same parent licence gate | §31.6; model is derivative |
| Torch/safetensors training files | not shipped at runtime; build-time only | D135 (no Python at runtime) |

### 5.6 `Q14.g` — runtime notices

ONNX Runtime is MIT (LICENSE "Copyright (c) Microsoft Corporation", condition: copyright and permission notice in all copies) with a large `ThirdPartyNotices.txt` (includes ggml MIT, onnx-tensorrt MIT, and an LGPL debugging/reverse-engineering notice). llama.cpp/ggml is MIT (Copyright 2023–2026 The ggml authors). Both obligations are satisfied by one `THIRD_PARTY_NOTICES` file in the app bundle plus the licence texts in About; executable providers outside the CPU EP (CoreML/other vendor EP binaries) carry their own terms (Windows ML notices page shows per-vendor EULAs) — keep the CPU EP default and treat optional EPs as separately noticed.

### 5.7 `Q14.h` — export control and jurisdiction

Export control is a regulatory layer, not a licence term: Apache-2.0 is silent (MIT likewise); Llama 3.2 requires compliance with trade-compliance laws and its AUP; Gemma ToU §3.2 restricts use "in violation of applicable laws and regulations" and reserves remote restriction; no Gemma export clause was found in the ToU text (probe 2026-12-22). Public US material: BIS AI Diffusion framework (2025-01-15) did not control open-weight weights; 2026 CFR part 734 includes an AI model-weights FDP rule and §740.27 an AI licence exception; ECCN 4E091 names advanced AI model weights. Open-weight candidates here (Qwen3.5 ≤9B, Gemma 4 ≤12B, Llama 3.2 ≤3B, embedders) are far below the advanced-model thresholds discussed, and weights are fetched by the user from HF, not redistributed by us. Recommendation: record `source_url` and a `jurisdiction_notice` string in the manifest; `ensure` prints the source host; do not add an affirmative export gate we cannot adjudicate.

## 6. Try-outs and evaluation

| # | Try-out | Method | Result | Verdict | Artifact |
|---|---|---|---|---|---|
| 1 | HF API licence/gated/revision/sha pull | `GET /api/models/<repo>?blobs=true` ×45, search lists ×13 | 45 repos measured, 43 licensed tags, 2 missing, 5 gated manual, 0 `other`; all sha/lastModified recorded | licence table is reproducible | `data/R14-hf-*.json` |
| 2 | Licence text reconciliation | Read 32 primary pages (licence files, cards, Gemma ToU/PUP, Llama licence, HF docs, paper, minisign/TUF/SLSA, ORT/llama.cpp) | arctic-xs tag missing but README says Apache-2; EmbeddingGemma-300M README is HTTP 401 (gated); most repos lack LICENSE file | trust parent text, not tag | `data/R14-licences.json` |
| 3 | Quant manifest check | HF API sizes + `lfs.sha256` for Qwen3.5-0.8B Q4_K_M (unsloth 532,517,120 B / `bd258782…`; bartowski 579,615,840 B / `fb044e93…`), jina-code int8 161,895,621 B / `ed45870…` | manifest fields populated without downloading | pinned table usable | `data/R14-hf-Qwen_Qwen3.5-0.8B.json` etc. |
| 4 | Blocked probe | Weight download / local licence scan | Not run: no weights needed; protocol forbids downloads >200 MB | modelled/API-only | — |

## 7. Observations

- A licence tag is a label, and the label is written by whichever tool produced the card; the licence text in the repo/upstream controls (HF docs). Derivative metadata is actively lossy (arXiv 2605.24383), and a derivative can be ungated while its parent is gated.
- Almost no candidate ships a `LICENSE` file; the "store the licence and NOTICE file in the snapshot" requirement (§30.4) needs a `licence_text_url` + `licence_text_sha256` fallback, and "NOTICE" is empty for most models.
- Gemma 4's Apache-2.0 switch makes it the cleanest Gemma in the pool; Gemma 3 and EmbeddingGemma-300M remain under the older ToU and are the only assets blocked by `gated: manual` for an unattended `ensure`.
- The strictest obligations in the candidate pool are Llama 3.2's (naming, notice, AUP, MAU), not any Apache-2.0 asset.
- `license: other` did not appear in the 45 candidates but is the standard pattern for Llama-4-era bartowski repos (observed in search results) — the manifest parser must handle it as "must read LICENSE/license_name", never as a licence id.
- No upstream signs model weight bytes; HF commit signatures authenticate commits, not a published blob digest. Our manifest is the only place a sha256 can come from that the client has reason to believe.

## 8. Suggestions

1. **S1 — manifest licence block** (<1 h): extend §30.2 with `licence` (SPDX or `Gemma-Terms-of-Use`/`Llama-3.2-Community` id), `licence_name`, `licence_url`, `licence_text_sha256`, `derived_from[]` (repo@sha), `gate = none|accept|manual`, `use_context`. Implies §30.2 change.
2. **S2 — licence gate is real at `ensure`** (days): print size, licence id and source before consent; refuse when licence forbids the requested context (e.g. CC-BY-NC-4.0 in a commercial context) with the purchase/alternative hint, not a silent skip (§30.4). Implies fetcher state machine in 20-17.
3. **S3 — sign the manifest** (days): offline Ed25519 minisign key, detached `.minisig` over the release manifest, public key embedded, `manifest_version` + `expires`; double-signed rotation transition. Implies new §30.4 bullet, R236 and NFR66 test.
4. **S4 — trust only our sha256** (days): verify size+sha256 from the signed manifest at fetch and load; cross-check HF commit sha and LFS sha256 as diagnostics only; never trust an HF tag or derived repo licence; full-hash default; quarantine on mismatch. Implies §30.4 wording + 20-17 verifier tests.
5. **S5 — derivative licence resolution** (<1 h + tests): require `derived_from` for GGUF/ONNX/fine-tune assets; fetch parent licence; reject `license: other` without `license_name`/link; record inherited licence. Implies §30.2.
6. **S6 — packaging/notices** (days): ship `THIRD_PARTY_NOTICES` (ORT + ThirdPartyNotices + llama.cpp/ggml MIT), keep weights out of the app bundle, `export`/`import` archive carries manifest + licence/notice. Implies 20-20 deliverables.
7. **S7 — gated assets UX** (days): detect 401/403, print the HF acceptance URL; never store an HF token implicitly; support a user-supplied local blob subject to the same licence gate. Implies 20-17.
8. **S8 — jurisdiction notice** (<1 h): `jurisdiction_notice` field and `source_url` in manifest; no legal gate. Implies §30.2.
9. **S9 — keep CC-BY-NC candidates** (<1 h): no exclusion; gate + purchase path; list the Jina commercial route in the plan. Implies §3.3 register entry.

## 9. Summary

- Permissive (Apache-2.0/MIT): Qwen3.5, Qwen3, Gemma 4, EmbeddingGemma-2, bge, jina-code, jina-reranker-v1-turbo, MiniLM, nomic, arctic-embed, Qwen3-Embedding/Reranker, ModernBERT rerankers — optional install, notices only.
- Gemma ToU: Gemma 3, EmbeddingGemma-300M — gated manual, pass-through use restrictions, remote-restriction clause.
- Llama 3.2 Community: 700M MAU, "Built with Llama", derivative name prefix, notice file, AUP, gated manual.
- CC-BY-NC-4.0: jina-embeddings-v3, jina-reranker-v2/v3 — optional + non-commercial gate; purchase for commercial.
- Tags are not trustworthy: 59.0% derivative links drop parent licence; Unsloth hard-codes apache-2.0; arctic-xs tag missing; most repos have no LICENSE file.
- Runtime: ONNX Runtime and llama.cpp are MIT; bundle with notices. Weights are never bundled in the app binary.
- Signature policy: minisign Ed25519 over the release manifest with an embedded key, TUF-style version/expiry/rotation rules, sha256 from our audited manifest at fetch and load, Cosign/SLSA for the app release, all verifiable offline.
- Export control is a regulatory layer, not a licence term; record source + notice, no affirmative gate.

## 10. Conclusion

The asset set is distributable under the standing policy: nothing is excluded, the permissive core (Qwen3.5, Gemma 4, EmbeddingGemma-2, bge, jina-code, MiniLM, etc.) can ship as optional `ensure` installs with notice files, the gated Gemma ToU and Llama 3.2 assets are optional user-accepted installs with recorded pass-through obligations, and the two CC-BY-NC rerankers stay visible behind a non-commercial gate with a purchase path. The binding engineering decisions are (1) the manifest is the trust root — licence block with inherited-from and text hash, and (2) the manifest must be signed (minisign Ed25519, offline key, embedded public key, monotonic version/expiry) with sha256 verified at fetch and load. Confidence high; what would change it: a Gemma ToU appendix naming EmbeddingGemma (already gated) or a Gemma 4 policy change; a vendor clarifying that CC-BY-NC weights may be used commercially; or an official upstream signing scheme for HF LFS objects, which would replace our L1 trust root.

## 11. Sources

**Primary (read 2026-12-22):** HF API `/api/models/<repo>?blobs=true` for 45 repos + 13 searches (`data/R14-hf-*.json`); `Qwen/Qwen3.5-0.8B` `LICENSE` and card; `google/gemma-4-E2B-it` card; `gemma.ai/resources/apache-2/` (Gemma 4 licence page, plain Apache 2.0); `ai.google.dev/gemma/terms` and `gemma.ai/resources/terms/` (Gemma ToU, last modified 2026-04-01); `ai.google.dev/gemma/prohibited_use_policy` (last modified 2024-02-21); `meta-llama/llama-models` `models/llama3_2/LICENSE` (release 2024-09-25); `google/embeddinggemma-2` card; `BAAI/bge-small-en-v1.5` and `bge-reranker-v2-m3` cards; `jinaai/jina-reranker-v2-base-multilingual` card; `Snowflake/snowflake-arctic-embed-xs`/`-s` cards; `nomic-ai/nomic-embed-text-v1.5`, `Qwen/Qwen3-Embedding-0.6B`, `Qwen/Qwen3-Reranker-0.6B`, `sentence-transformers/all-MiniLM-L6-v2`, `Alibaba-NLP/gte-reranker-modernbert-base`, `unsloth/Qwen3.5-0.8B-GGUF`, `bartowski/Qwen_Qwen3.5-0.8B-GGUF` cards; HF docs `model-cards`, `models-gated` (incl. `extra_gated_eu_disallowed`), `repositories-licenses`, `security`; arXiv 2605.24383 (*Who Writes the License?*, read 2026-12-22); `microsoft/onnxruntime` `LICENSE` + `ThirdPartyNotices.txt`; `ggml-org/llama.cpp` `LICENSE`; minisign README (Ed25519 keys, minisign2 caveat); TUF specification (latest, server-modified 2026-10-08); Sigstore docs/FAQ and Cosign repo; SLSA v1.1 levels; 15 CFR 734/740.27 (2026) and BIS AI Diffusion framework (2025-01-15).
**Secondary (context, 2026-12-22):** Google Open Source Blog (2026-04-02, Gemma 4 Apache-2.0); Licenseware wiki on HF licensing/gating; third-party pages on Gemma 3 and Gemma 4 policy (used only where primary text confirmed); Open Weight Licenses summaries (used only to locate primary text).

## 12. Proposed change list

| Target | Change |
|---|---|
| spec §30.2 | extend manifest with `licence_name`, `licence_url`, `licence_text_sha256`, `derived_from[]`, `gate`, `use_context`, `jurisdiction_notice` |
| spec §30.4 | add the manifest-signing policy (minisign Ed25519, offline key, embedded pubkey, version/expiry/rotation) and the use-context licence gate |
| spec §30.3 / §30.8 | `assets.db` keeps licence id + text hash; `export`/`import` carries manifest + licence/notice |
| spec §3.3 / D68 register | add model-asset licence entries (Gemma ToU, Llama 3.2, CC-BY-NC-4.0) with mitigation; no exclusions |
| spec Annex E | new decision row (D141): manifest signing = offline minisign Ed25519 + TUF-style rollback/freeze rules; app release = Cosign + SLSA provenance |
| spec R236 / NFR66 | verification test includes manifest signature, missing-tag/parent-licence case, 401 gated asset |
| roadmap 20-17 | fetcher checklist: parent-licence resolution, `license: other` handling, gated 401 flow, full-hash verification, signed manifest |
| roadmap 20-20 | packaging: THIRD_PARTY_NOTICES (ORT + llama.cpp), weights never in app bundle, offline export archive format |
