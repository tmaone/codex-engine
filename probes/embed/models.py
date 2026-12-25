#!/usr/bin/env python3
"""Model adapters for the 2-R47 part-2 benchmark.

Encoding models (ONNX via onnxruntime, 4 threads): bge-small-en-v1.5 (control), granite-97m-r2,
harrier-oss-v1-270m.
Decoder-style models (GGUF via llama-server): embeddinggemma-300m (QAT Q8_0), Qwen3-Embedding-0.6B
(Q8_0).
Rerankers: bge-reranker-v2-m3 (ONNX int8), Qwen3-Reranker-0.6B (GGUF Q8_0 via /v1/rerank).
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import time

import numpy as np
import requests

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
MODELS = os.path.join(REPO, "data", "emb", "models")
BGE_DIR = os.environ.get("CODEX_BGE_DIR") or os.path.expanduser(
    "~/.hermes/cache/scratch/f1/models/bge-small-en-v1.5")
LLAMA_SERVER = "/opt/homebrew/bin/llama-server"
MAX_LEN = 256
THREADS = int(os.environ.get("EMB_THREADS", "4"))


# --------------------------------------------------------------------------- ONNX encoders
class OnnxEncoder:
    def __init__(self, name, model_path, tokenizer_path, pooling, dim, query_prefix="",
                 doc_prefix="", max_len=MAX_LEN, threads=THREADS, batch=16, note=""):
        import onnxruntime as ort
        from tokenizers import Tokenizer
        self.name = name
        self.kind = "onnx"
        self.pooling = pooling
        self.dim = dim
        self.query_prefix = query_prefix
        self.doc_prefix = doc_prefix
        self.max_len = max_len
        self.batch = batch
        self.note = note
        self.model_path = model_path
        self.size_bytes = sum(os.path.getsize(os.path.join(dp, f)) for dp, _, fs in os.walk(os.path.dirname(model_path)) for f in fs)
        self.tok = Tokenizer.from_file(tokenizer_path)
        self.tok.enable_truncation(max_length=max_len)
        pad_id = 0
        pad_tok = None
        for cand in ("[PAD]", "<|endoftext|>", "<pad>", "[pad]"):
            i = self.tok.token_to_id(cand)
            if i is not None:
                pad_id, pad_tok = i, cand
                break
        if pad_tok is None:
            pad_id, pad_tok = 0, self.tok.id_to_token(0) or "[PAD]"
        self.tok.enable_padding(pad_id=pad_id, pad_token=pad_tok)
        so = ort.SessionOptions()
        so.intra_op_num_threads = threads
        so.inter_op_num_threads = 1
        so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
        self.sess = ort.InferenceSession(model_path, sess_options=so,
                                         providers=["CPUExecutionProvider"])
        self.input_names = {i.name for i in self.sess.get_inputs()}
        self.out_name = self.sess.get_outputs()[0].name

    def embed(self, texts: list[str]) -> np.ndarray:
        # length-sorted batching: one long unit otherwise pads its whole batch to 256 tokens
        order = sorted(range(len(texts)), key=lambda i: len(texts[i]))
        out = [None] * len(texts)
        for i in range(0, len(order), self.batch):
            sel = order[i:i + self.batch]
            chunk = [texts[j] for j in sel]
            encs = self.tok.encode_batch(chunk)
            ids = np.array([e.ids for e in encs], dtype=np.int64)
            mask = np.array([e.attention_mask for e in encs], dtype=np.int64)
            feed = {"input_ids": ids, "attention_mask": mask}
            if "token_type_ids" in self.input_names:
                feed["token_type_ids"] = np.zeros_like(ids)
            h = self.sess.run([self.out_name], feed)[0]
            if h.ndim == 2:  # sentence_embedding output: pooling is baked into the export
                v = h
            elif self.pooling == "cls":
                v = h[:, 0, :]
            elif self.pooling == "last":
                last = np.clip(mask.sum(axis=1) - 1, 0, h.shape[1] - 1)
                v = h[np.arange(len(chunk)), last, :]
            else:  # mean over non-pad tokens
                m = mask[:, :, None].astype(np.float32)
                v = (h * m).sum(axis=1) / np.maximum(m.sum(axis=1), 1e-9)
            v = v / np.maximum(np.linalg.norm(v, axis=1, keepdims=True), 1e-9)
            for k, j in enumerate(sel):
                out[j] = v[k].astype(np.float32)
        return np.vstack(out) if out else np.zeros((0, self.dim), dtype=np.float32)

    def embed_queries(self, texts):
        return self.embed([self.query_prefix + t for t in texts])

    def embed_docs(self, texts):
        return self.embed([self.doc_prefix + t for t in texts])

    def close(self):
        pass


# --------------------------------------------------------------------------- llama-server
class LlamaServer:
    def __init__(self, gguf, port, mode="embeddings", pooling=None, ctx=512, ubatch=1024,
                 parallel=4, ngl=99, extra=()):
        self.port = port
        self.mode = mode
        self.proc = None
        self.log = f"/tmp/llama_srv_{port}.log"
        args = [LLAMA_SERVER, "-m", gguf, "--port", str(port), "--host", "127.0.0.1",
                "--ctx-size", str(ctx), "--ubatch-size", str(ubatch), "--parallel", str(parallel),
                "-ngl", str(ngl), "--no-warmup"]
        if mode == "embeddings":
            args += ["--embeddings"]
        elif mode == "rerank":
            args += ["--reranking"]
        if pooling:
            args += ["--pooling", pooling]
        args += list(extra)
        self.args = args
        f = open(self.log, "w")
        self.proc = subprocess.Popen(args, stdout=f, stderr=subprocess.STDOUT)
        t0 = time.time()
        while time.time() - t0 < 120:
            try:
                r = requests.get(f"http://127.0.0.1:{port}/health", timeout=1)
                if r.status_code == 200 and r.json().get("status") == "ok":
                    return
            except Exception:
                pass
            if self.proc.poll() is not None:
                raise RuntimeError(f"llama-server exited: {open(self.log).read()[-1500:]}")
            time.sleep(0.3)
        raise RuntimeError(f"llama-server did not become healthy: {open(self.log).read()[-1500:]}")

    def stop(self):
        if self.proc and self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(10)
            except Exception:
                self.proc.kill()


class LlamaEmbedder:
    def __init__(self, name, gguf, port, pooling=None, dim=768, query_prefix="", doc_prefix="",
                 batch=32, ctx=512, parallel=4, ubatch=1024, ngl=99):
        self.name = name
        self.kind = "llama.cpp"
        self.dim = dim
        self.query_prefix = query_prefix
        self.doc_prefix = doc_prefix
        self.batch = batch
        self.srv = LlamaServer(gguf, port, "embeddings", pooling=pooling, ctx=ctx, ubatch=ubatch,
                               parallel=parallel, ngl=ngl)
        self.size_bytes = os.path.getsize(gguf)

    def embed(self, texts: list[str]) -> np.ndarray:
        order = sorted(range(len(texts)), key=lambda i: len(texts[i]))
        out = [None] * len(texts)
        for i in range(0, len(order), self.batch):
            sel = order[i:i + self.batch]
            chunk = [texts[j] for j in sel]
            r = requests.post(f"http://127.0.0.1:{self.srv.port}/v1/embeddings",
                              json={"input": chunk, "model": self.name}, timeout=900)
            r.raise_for_status()
            data = sorted(r.json()["data"], key=lambda d: d["index"])
            embs = np.array([d["embedding"] for d in data], dtype=np.float32)
            embs = embs / np.maximum(np.linalg.norm(embs, axis=1, keepdims=True), 1e-9)
            for k, j in enumerate(sel):
                out[j] = embs[k]
        return np.vstack(out).astype(np.float32)

    def embed_queries(self, texts):
        return self.embed([self.query_prefix + t for t in texts])

    def embed_docs(self, texts):
        return self.embed([self.doc_prefix + t for t in texts])

    def close(self):
        self.srv.stop()


# --------------------------------------------------------------------------- rerankers
class OnnxReranker:
    def __init__(self, name, model_path, tokenizer_path, max_len=512, threads=THREADS, batch=8):
        import onnxruntime as ort
        from tokenizers import Tokenizer
        self.name = name
        self.kind = "onnx-cross-encoder"
        self.max_len = max_len
        self.batch = batch
        self.tok = Tokenizer.from_file(tokenizer_path)
        self.tok.enable_truncation(max_length=max_len)
        self.tok.no_padding()
        so = ort.SessionOptions()
        so.intra_op_num_threads = threads
        so.inter_op_num_threads = 1
        so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
        self.sess = ort.InferenceSession(model_path, sess_options=so, providers=["CPUExecutionProvider"])
        self.input_names = {i.name for i in self.sess.get_inputs()}
        self.out_name = self.sess.get_outputs()[0].name
        self.size_bytes = os.path.getsize(model_path)
        self.cls_id = next(self.tok.token_to_id(t) for t in ("[CLS]", "<s>", "<cls>")
                           if self.tok.token_to_id(t) is not None)
        self.sep_id = next(self.tok.token_to_id(t) for t in ("[SEP]", "</s>", "<sep>")
                           if self.tok.token_to_id(t) is not None)

    def score(self, pairs: list[tuple[str, str]]) -> np.ndarray:
        scores = []
        for i in range(0, len(pairs), self.batch):
            chunk = pairs[i:i + self.batch]
            ids, mask = [], []
            for q, d in chunk:
                a = self.tok.encode(q, add_special_tokens=False).ids
                b = self.tok.encode(d, add_special_tokens=False).ids
                seq = [self.cls_id] + a + [self.sep_id] + b + [self.sep_id]
                seq = seq[:self.max_len]
                ids.append(seq)
                mask.append([1] * len(seq))
            m = max(len(x) for x in ids)
            ids = np.array([x + [0] * (m - len(x)) for x in ids], dtype=np.int64)
            mask = np.array([x + [0] * (m - len(x)) for x in mask], dtype=np.int64)
            feed = {"input_ids": ids, "attention_mask": mask}
            if "token_type_ids" in self.input_names:
                feed["token_type_ids"] = np.zeros_like(ids)
            logits = self.sess.run([self.out_name], feed)[0]
            s = logits[:, 0] if logits.ndim == 2 else logits.reshape(-1)
            scores.extend(s.tolist())
        return np.array(scores, dtype=np.float32)

    def close(self):
        pass


class LlamaReranker:
    def __init__(self, name, gguf, port, ctx=8192, parallel=4, ubatch=2048):
        self.name = name
        self.kind = "llama.cpp-rerank"
        self.srv = LlamaServer(gguf, port, "rerank", pooling="rank", ctx=ctx, ubatch=ubatch,
                               parallel=parallel, ngl=99)
        self.size_bytes = os.path.getsize(gguf)

    def score(self, pairs: list[tuple[str, str]]) -> np.ndarray:
        # group by query; /v1/rerank takes one query + N documents
        byq = {}
        for i, (q, d) in enumerate(pairs):
            byq.setdefault(q, []).append((i, d))
        out = np.zeros(len(pairs), dtype=np.float32)
        for q, items in byq.items():
            docs = [d for _, d in items]
            r = requests.post(f"http://127.0.0.1:{self.srv.port}/v1/rerank",
                              json={"query": q, "documents": docs, "top_n": len(docs),
                                    "model": self.name}, timeout=1200)
            r.raise_for_status()
            data = r.json()
            res = data.get("results") or data.get("data") or []
            for it in res:
                out[items[it["index"]][0]] = it["relevance_score"]
        return out

    def close(self):
        self.srv.stop()


# --------------------------------------------------------------------------- registry
P_EMB = "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery: "


def build(name: str):
    """Instantiate a model by short name."""
    if name == "bge-small":
        d_old = BGE_DIR
        d_new = os.path.join(MODELS, "bge-small")
        mpath = os.path.join(d_old, "model_int8.onnx")
        tpath = os.path.join(d_old, "tokenizer.json")
        if not os.path.isfile(mpath):
            mpath = os.path.join(d_new, "onnx/model_int8.onnx")
            tpath = os.path.join(d_new, "tokenizer.json")
        return OnnxEncoder("bge-small-en-v1.5", mpath, tpath, "cls", 384,
                           query_prefix="Represent this sentence for searching relevant passages: ",
                           note="ONNX int8, control (2-R34); sha256 bf64d054... (same file as the pipeline's)")
    if name == "granite-97m":
        d = os.path.join(MODELS, "granite-97m")
        return OnnxEncoder("granite-97m-multilingual-r2", os.path.join(d, "onnx/model_int8.onnx"),
                           os.path.join(d, "tokenizer.json"), "cls", 384, note="ONNX int8 (onnx-community)")
    if name == "harrier-270m":
        d = os.path.join(MODELS, "harrier-270m")
        return OnnxEncoder("harrier-oss-v1-270m", os.path.join(d, "onnx/model_quantized.onnx"),
                           os.path.join(d, "tokenizer.json"), "last", 640, query_prefix=P_EMB,
                           note="ONNX int8 weight-only, last-token pooling")
    if name == "embeddinggemma":
        return LlamaEmbedder("embeddinggemma-300m", os.path.join(MODELS, "gemma-300m/embeddinggemma-300m-qat-Q8_0.gguf"),
                             port=10091, pooling="mean", dim=768,
                             query_prefix="task: search result | query: ",
                             doc_prefix="title: none | text: ", batch=32, ctx=4096)
    if name == "qwen3-emb":
        return LlamaEmbedder("Qwen3-Embedding-0.6B", os.path.join(MODELS, "qwen3-emb-06b/Qwen3-Embedding-0.6B-Q8_0.gguf"),
                             port=10092, pooling="last", dim=1024, query_prefix=P_EMB, batch=16, ctx=4096)
    if name == "gte-modernbert":
        d = os.path.join(MODELS, "gte-modernbert")
        return OnnxEncoder("gte-modernbert-base", os.path.join(d, "onnx/model_int8.onnx"),
                           os.path.join(d, "tokenizer.json"), "cls", 768,
                           note="ONNX int8 official (2-R47c challenger)")
    if name == "pplx-embed":
        # official onnx/model_quantized.onnx fails in ORT 1.32 (Reshape in repeat_kv) at any batch;
        # the tss-deposium int8 export of the same weights runs at batch 1
        d = os.path.join(MODELS, "pplx-embed-06b-alt")
        return OnnxEncoder("pplx-embed-v1-0.6b", os.path.join(d, "onnx/model_quantized.onnx"),
                           os.path.join(d, "tokenizer.json"), "mean", 1024, batch=1,
                           note="ONNX int8 (tss-deposium export; official ONNX fails ORT Reshape), batch=1; mean pooling; no instruction prefix")
    if name == "jina-v5-nano":
        # CC-BY-NC-4.0 — evaluation only (protocol 28 §6: licence gates shipping, not evaluation)
        return LlamaEmbedder("jina-embeddings-v5-text-nano-retrieval",
                             os.path.join(MODELS, "jina-v5-nano/v5-nano-retrieval-Q8_0.gguf"),
                             port=10094, pooling="last", dim=768,
                             query_prefix="Query: ", doc_prefix="Document: ", batch=32, ctx=4096)
    if name == "jina-reranker-v3":
        # CC-BY-NC-4.0 — evaluation only; listwise model through llama.cpp /v1/rerank (validated below)
        return LlamaReranker("jina-reranker-v3", os.path.join(MODELS, "jina-reranker-v3/jina-reranker-v3-Q4_K_M.gguf"),
                             port=10095, ctx=16384, parallel=1, ubatch=4096)
    if name == "bge-reranker":
        d = os.path.join(MODELS, "bge-reranker")
        return OnnxReranker("bge-reranker-v2-m3", os.path.join(d, "onnx/model_int8.onnx"),
                            os.path.join(d, "tokenizer.json"))
    if name == "qwen3-reranker":
        return LlamaReranker("Qwen3-Reranker-0.6B", os.path.join(MODELS, "qwen3-rerank-06b/qwen3-reranker-0.6b-q8_0.gguf"),
                             port=10093)
    raise KeyError(name)
