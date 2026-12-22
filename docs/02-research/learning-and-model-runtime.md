# Model runtime and learning for codex-engine (round 15, 2026-12-22)

Sources: round-12 `model-pipeline.md` (V278–V285) re-read; fresh fan-out research on local LLM
runtimes, constrained decoding, asset stores, agent-memory learning and deletion governance
(V300–V312). Web sources are cited inline; claims marked UNVERIFIED are single-source.

## 1. Local LLM runtimes and structured output

- **Constrained decoding is the reliability lever for small models.** Grammar/FSM masking at the
  logit layer (GBNF in llama.cpp, EBNF in MLX-LM, LLGuidance in llama.cpp and ONNX Runtime GenAI)
  raises schema-valid output to ~99.4–100 % on tool-call sets; throughput tax is roughly 5–15 % on
  CPU, higher on some accelerators. A June-2026 comparison on Apple Silicon (MLX 0.21, llama.cpp
  b4900, Outlines 0.1.4; 5,000 tool calls) reported schema fidelity 100 % (Outlines/MLX), 99.8 %
  (llama.cpp GBNF), 99.4 % (logit bias). Grammar compilation is cached per schema; grammars handle
  structure, not semantics — semantic validation (types, value ranges, enums) is a second layer.
  <https://contracollective.com/blog/structured-outputs-apple-silicon-outlines-llama-cpp-grammars-mlx-2026> ·
  <https://github.com/microsoft/onnxruntime-genai/blob/main/docs/ConstrainedDecoding.md> ·
  <https://github.com/ggml-org/llama.cpp/blob/master/docs/llguidance.md> ·
  <https://localaimaster.com/blog/json-mode-grammars-guide>
- **ONNX Runtime GenAI** integrates LLGuidance for Lark grammars, JSON Schema and regex;
  `tokenizer.json` must mark tool-call tokens special; engine/tokenizer/compiled-grammar assets
  are reused across requests. **llama.cpp** supports GBNF natively and LLGuidance as a build
  option; `json_schema_to_grammar` converts JSON Schema; some JSON Schema features (unbounded
  ranges) need explicit expansions. **mistral.rs** exposes typed `generate_structured<T>` via
  `schemars`, plus an agentic loop and MCP client.
  <https://github.com/ggml-org/llama.cpp/blob/master/docs/llguidance.md> ·
  <https://docs.mistralrs.dev/reference/rust-sdk/>
- **Rust inference options (Dec 2026):** `ort` 2.0.0-rc.15 (ONNX Runtime 1.31; CPU/CoreML/CUDA
  EPs; still RC, pin exact version) is the pragmatic default for embeddings, rerankers and
  classifiers; `llama-cpp-2` / llama.cpp bindings have the widest GGUF + hardware coverage (C++
  FFI boundary); `mistral.rs` is Rust-native and serves GGUF/safetensors with structured output;
  `candle` is a pure-Rust framework but batching/serving are DIY; ONNX GenAI is an alternative LLM
  path with constrained decoding. Keep Python for conversion/training only.
  <https://www.ozercemkelahmet.com/articles/rust-for-ai> ·
  <https://github.com/EricLBuehler/mistral.rs> ·
  <https://ml-rust.github.io/state/>
- **Small-model behaviour:** models under ~3B frequently emit markdown fences, wrong fields or
  broken JSON without constraints; a repair/re-ask ladder plus grammar works better than prompting.
  Qwen3.5 0.8B/2B/4B are Apache-2.0; 4B Q4_K_M ≈ 2.7 GB; 0.8B Q4 ≈ 0.5 GB. Throughput on M4/16 GB:
  0.8B 8-bit 111.6 tok/s decode, 2,509 tok/s prefill; 4B Q4 29.7 tok/s (round-12 research V285).
  <https://github.com/Tunedness/SlmStrict> · <https://localaimaster.com/blog/json-mode-grammars-guide>

## 2. Model asset stores and manifests

- **Hugging Face cache:** `models--org--repo/{blobs,refs,snapshots}`; files stored once in
  content-addressed `blobs/`, snapshots symlink to blobs; newer `hf_xet` uses one shared blob
  store; `HF_HOME`/`HF_ENDPOINT` configure location/mirror.
  <https://huggingface.co/docs/hub/local-cache>
- **Ollama store:** `~/.ollama/models/{blobs/sha256-<hex>,manifests/registry.ollama.ai/...}` — OCI
  image manifest with layer digests and media types; human-readable manifest → blob files;
  content-addressed and deduplicated across tags. **LM Studio** stores GGUFs by publisher/repo.
  <https://www.codemag.com/Article/264031/Running-Large-Language-Models-Locally-Using-Ollama> ·
  <https://docs.rs/rullama-provider/latest/src/rullama_provider/local_llm/ollama_cache.rs.html>
- **fastembed-rs** uses `.fastembed_cache` (override `FASTEMBED_CACHE_DIR`; `HF_HOME` respected),
  pulls selected ONNX files via `hf-hub`; its model registry is a fixed enum, which is why
  unsupported models need user-defined entries. <https://docs.rs/fastembed/latest/src/fastembed/common.rs.html>
- **Archiving practice:** pin revision, hash every layer, keep model card + LICENSE + tokenizer +
  config, record quantization and sampler settings; models are immutable and re-downloadable, so
  the local store can be a cache with an explicit manifest rather than a package.
  <https://www.bigiron.cc/guides/archiving-open-weight-models-locally-downloads-checksums-licences-and-offline-mode>

## 3. Learning architectures

- **Procedural memory.** Memp (ACL Findings 2026) distils past trajectories into fine-grained
  step instructions and script-like abstractions, with a regimen that updates, corrects and
  deprecates entries; migrating procedural memory to a weaker model still yields gains.
  ReMe (2025-12) adds dynamic refine/forget; Skill-Pro (2602.01869) extracts executable Skills
  with activation/execution/termination conditions and a Non-Parametric PPO gate; H-EPM
  (2512.07287) blends episodic recall with procedural execution via a tool graph.
  <https://aclanthology.org/2026.findings-acl.866/> · <https://arxiv.org/abs/2602.01869> ·
  <https://arxiv.org/html/2512.07287v2> · <https://arxiv.org/html/2512.10696>
- **Case-based deployment learning.** CASCADE (2605.06702) formalises deployment-time learning
  as a contextual bandit over an evolving episodic memory with no-regret guarantees across 16
  tasks — reuse is a principled explore/exploit choice, not append-only storage.
  <https://arxiv.org/pdf/2605.06702v1>
- **Tool-use memory.** MemToolAgent (2606.07909) extracts structured memory entries from
  environment and user feedback, retrieves dynamic top-n, and improves tool use without
  fine-tuning; a 2026 survey (2602.06052) organises memory as episodic, semantic, sensory,
  working and procedural under user- and agent-centric views.
  <https://arxiv.org/html/2606.07909v2> · <https://arxiv.org/html/2602.06052v2>
- **Calibrated ranking / selection.** Preference learning from accept/reject and corrections is
  a contextual bandit; calibration (isotonic/Platt) is needed before any probability band is
  shown to a user (already in §26.4).

## 4. Privacy, forgetting and audit

- **Forgetful but Faithful** (2512.12856): the Memory-Aware Retention Schema (MaRS) — a retention
  schema with six forgetting policies (age, low importance, sensitivity, …) and the FiFA benchmark
  (narrative coherence, goal completion, social recall, privacy preservation, cost). The paper's
  abstract does **not** claim typed stores (episodic, semantic, social, task) or per-item
  provenance/consent/audit fields — that attribution was corrected in the implementation research
  (`20-R7` §3.2). **Auditable Personal Memory** (PILA 2026) is the source for the auditability
  stance: users should see what was stored, transformed, retrieved,
  shared or put into a parametric representation, and whether deletion had effect.
  <https://arxiv.org/html/2512.12856> · <https://pila26-workshop.github.io/assets/papers/auditable-personal-memory.pdf>
- **Deletion is not one SQL statement.** The 2026 survey on self-evolving agents (2611.26983)
  shows deletion must propagate through summaries, skills, derived features, cached embeddings
  and parametric adapters; reader non-use does not prove cleanup. Cortex (governed memory engine)
  implements consolidation, salience-scaled forgetting, contradiction supersession, tenant
  isolation and an exportable audit trail; Mi-Memory (2607.18975) proposes a lifecycle contract
  with typed evidence payloads and lineage. GDPR / EU AI Act direction: higher bar on audit and
  human oversight. <https://arxiv.org/abs/2611.26983> · <https://www.subomi.net/papers/cortex-governed-memory.pdf> ·
  <https://arxiv.org/html/2607.18975> · <https://blogs.oracle.com/developers/from-rag-to-memory-systems-building-stateful-ai-architecture>
- **Implication:** learning must be a set of *inspectable, scoped, versioned* stores with
  tombstones and lineage; parametric adaptation (LoRA) must be an explicitly tracked derived
  artifact with its own deletion path, never an opaque side effect.

## 5. Consequences for codex-engine

1. The model layer is **ours**: manifest + content-addressed store + loader + parameter registry
   + memory governor, in `codex-models`; no package manager and no external daemon.
2. One runtime trait over `ort` (embed/rerank/classify) and `llama.cpp`/ONNX GenAI (LLM with
   grammar-constrained JSON Schema output); no Python at runtime.
3. Three **soft** runtime tiers: slim 400–700 MB, standard 2.0–2.5 GB, max 4–5 GB including the
   local LLM; `max` may become the default when NL fidelity warrants; degrade in a fixed order.
4. Learning is a first-class subsystem (`codex-learn`): signal → case/preference/recipe store →
   retrieval at decision points → periodic offline distillation/eval → optional LoRA; every
   artifact is scoped, versioned, exportable and deletable.
5. New research needed (tracked in `docs/20-implementation`): measured tier RSS on M-series and
   x86_64; grammar/JSON-Schema coverage and CPU tax for our Contract schema; learning-store
   eval harness; deletion propagation through derived artifacts; LoRA on-device feasibility.
