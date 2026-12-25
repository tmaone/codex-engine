#!/usr/bin/env python3
"""Embedder for the graph's semantic query: bge-small-en-v1.5 ONNX int8 (384-d), CPU EP.

The model is the one measured in the close-out probe P3 (docs/2-research/data/closeout/
P3-ort-embeddings.md): int8 file 31.9 MiB / 33.8 MB, 384-d, 5.4 ms per short doc, 442 MiB peak
RSS, CPU execution provider (CoreML is slower and larger).  File sha256 seen here:
bf64d05457cb391fa88d045faf5927a15ea36d96228ddf23ea970087afdc1197 (matches P3-probe.json).

The model file is NOT part of the repo or the dataset.  Resolution order:
  $CODEX_BGE_DIR, data/graph/models/bge-small-en-v1.5, ~/.hermes/cache/scratch/f1/models/...
If the file is absent the caller falls back to TfidfEmbedder (pure numpy), and the store records
`embedder: tfidf` so mixed indexes are never compared silently.
"""
from __future__ import annotations

import hashlib
import os
import re

import numpy as np

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
MODEL_NAME = "Xenova/bge-small-en-v1.5 onnx/model_int8.onnx (384-d, CLS pooling)"
MODEL_SHA = "bf64d05457cb391fa88d045faf5927a15ea36d96228ddf23ea970087afdc1197"
MODEL_DIRS = [
    os.environ.get("CODEX_BGE_DIR", ""),
    os.path.join(REPO, "data", "graph", "models", "bge-small-en-v1.5"),
    os.path.expanduser("~/.hermes/cache/scratch/f1/models/bge-small-en-v1.5"),
]


class OnnxEmbedder:
    def __init__(self, model_dir: str, threads: int = 4, max_len: int = 256):
        import onnxruntime as ort
        from tokenizers import Tokenizer
        self.kind = "bge-small-int8-onnx"
        self.name = MODEL_NAME
        self.model_dir = model_dir
        self.model_path = os.path.join(model_dir, "model_int8.onnx")
        self.sha256 = hashlib.sha256(open(self.model_path, "rb").read()).hexdigest()
        self.tok = Tokenizer.from_file(os.path.join(model_dir, "tokenizer.json"))
        self.tok.enable_truncation(max_length=max_len)
        self.tok.enable_padding(pad_id=0, pad_token="[PAD]")
        so = ort.SessionOptions()
        so.intra_op_num_threads = threads
        so.inter_op_num_threads = 1
        so.graph_optimization_level = ort.GraphOptimizationLevel.ORT_ENABLE_ALL
        self.sess = ort.InferenceSession(self.model_path, sess_options=so,
                                         providers=["CPUExecutionProvider"])
        self.input_names = {i.name for i in self.sess.get_inputs()}
        out_shape = self.sess.get_outputs()[0].shape
        self.dim = int(out_shape[-1]) if isinstance(out_shape[-1], int) else 384

    def embed(self, texts: list[str], batch: int = 16) -> np.ndarray:
        out = []
        for i in range(0, len(texts), batch):
            chunk = texts[i:i + batch]
            encs = self.tok.encode_batch(chunk)
            ids = np.array([e.ids for e in encs], dtype=np.int64)
            mask = np.array([e.attention_mask for e in encs], dtype=np.int64)
            feed = {"input_ids": ids, "attention_mask": mask}
            if "token_type_ids" in self.input_names:
                feed["token_type_ids"] = np.zeros_like(ids)
            hidden = self.sess.run(None, feed)[0]
            cls = hidden[:, 0, :]  # bge-* uses CLS pooling
            norm = np.linalg.norm(cls, axis=1, keepdims=True)
            out.append(cls / np.maximum(norm, 1e-9))
        if not out:
            return np.zeros((0, self.dim), dtype=np.float32)
        return np.vstack(out).astype(np.float32)


# --------------------------------------------------------------------------- TF-IDF fallback
_WORD = re.compile(r"[a-z0-9]+")


def tfidf_tokens(text: str) -> list[str]:
    toks = _WORD.findall(text.lower())
    return toks + [f"{a}_{b}" for a, b in zip(toks, toks[1:])]


class TfidfEmbedder:
    """Pure-numpy TF-IDF (sparse -> dense 256-d projection not needed; dim = len(vocab))."""

    def __init__(self, docs: list[str], max_features: int = 4096):
        self.kind = "tfidf-fallback"
        self.name = "TF-IDF (unigram+bigram, l2-normalised, numpy)"
        df = {}
        for d in docs:
            for t in set(tfidf_tokens(d)):
                df[t] = df.get(t, 0) + 1
        top = sorted(df.items(), key=lambda kv: (-kv[1], kv[0]))[:max_features]
        self.vocab = {t: i for i, (t, _) in enumerate(sorted(top))}
        n = max(1, len(docs))
        self.idf = np.ones(len(self.vocab), dtype=np.float32)
        for t, i in self.vocab.items():
            self.idf[i] = float(np.log((1 + n) / (1 + df[t])) + 1.0)
        self.dim = len(self.vocab)
        self.sha256 = hashlib.sha256(("|".join(sorted(self.vocab))).encode()).hexdigest()
        self.model_path = ""

    def transform(self, texts: list[str]) -> np.ndarray:
        m = np.zeros((len(texts), self.dim), dtype=np.float32)
        for r, t in enumerate(texts):
            for tok in tfidf_tokens(t):
                j = self.vocab.get(tok)
                if j is not None:
                    m[r, j] += 1.0
        m *= self.idf
        norm = np.linalg.norm(m, axis=1, keepdims=True)
        return (m / np.maximum(norm, 1e-9)).astype(np.float32)

    def embed(self, texts: list[str], batch: int = 64) -> np.ndarray:
        return self.transform(texts)


def find_model_dir() -> str | None:
    for d in MODEL_DIRS:
        if d and os.path.isfile(os.path.join(d, "model_int8.onnx")) and \
                os.path.isfile(os.path.join(d, "tokenizer.json")):
            return d
    return None


def open_embedder(prefer: str = "auto", corpus: list[str] | None = None):
    """Return an embedder object.  prefer: auto | onnx | tfidf.

    GRAPH_EMBED_THREADS overrides the ONNX intra-op threads (default 4; the full 9,502-card
    store has ~122k units and is CPU-bound).
    """
    if prefer in ("auto", "onnx"):
        d = find_model_dir()
        if d:
            try:
                return OnnxEmbedder(d, threads=int(os.environ.get("GRAPH_EMBED_THREADS", "4")))
            except Exception as e:  # onnxruntime missing or model unreadable -> fallback
                if prefer == "onnx":
                    raise
                print(f"[embed] onnx embedder unavailable ({e!r}); using TF-IDF")
    if corpus is None:
        corpus = []
    return TfidfEmbedder(corpus)
