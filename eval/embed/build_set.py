#!/usr/bin/env python3
"""T216 / ORD-212 — build the frozen embedder-evaluation set over OUR corpus.

Deterministic: no randomness, no timestamps in the output. Writes:
  eval/embed/corpus.jsonl   one JSON object per corpus document {id, title, source, text}
  eval/embed/queries.jsonl  >= 200 queries with graded relevance {id, subset, query, grades, note}
  eval/embed/MANIFEST.json  sha256 of both files + counts + params (the freeze)

Relevance is built by construction from the document text (exact identifiers, titles,
keyphrases, code paths, the long-document slice) plus sixteen hand-written multilingual
queries. Grading rule: 2 = the document the query was taken from (or the document named by
the hand-written query); 1 = another document that contains the same identifier/path, or
shares >= 2 distinctive title words.
"""
from __future__ import annotations

import hashlib
import json
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(__file__).resolve().parent

CORPUS_GLOBS = [
    "docs/implementation/plans/*.md",
    "docs/implementation/records/dec/*.md",
    "tests/*.md",
    "benches/*.md",
]

STOP = set(
    """a an and are as at be by for from has have in into is it its of on or that the their this to
    was were will with not no but if then than so as we you our us his her they them he she i
    can could should would may might must do does did done make made over under more most less
    about also only just very much many any all each every some such same other another via per""".split()
)

IDENT_RE = re.compile(r"`([A-Za-z_][A-Za-z0-9_./:-]{4,})`")
PATH_RE = re.compile(r"`((?:crates|eval|docs|tests|benches|tools|scripts)/[A-Za-z0-9_./-]+)`")


def title_of(path: Path, text: str) -> str:
    for line in text.splitlines():
        if line.startswith("# "):
            return line[2:].strip()
    m = re.search(r'^title:\s*"(.+?)"\s*$', text, re.M)
    if m:
        return m.group(1).strip()
    return path.stem


def content_words(phrase: str) -> list[str]:
    words = re.findall(r"[A-Za-z][A-Za-z0-9-]+", phrase.lower())
    return [w for w in words if w not in STOP and len(w) > 2]


def load_docs() -> list[dict]:
    files: list[Path] = []
    for pattern in CORPUS_GLOBS:
        files.extend(sorted(ROOT.glob(pattern)))
    docs = []
    for path in files:
        rel = path.relative_to(ROOT).as_posix()
        text = path.read_text(encoding="utf-8", errors="replace")
        docs.append({"id": rel, "title": title_of(path, text), "source": rel, "text": text})
    return docs


def doc_freq(docs: list[dict], token: str) -> int:
    return sum(1 for d in docs if token in d["text"])


def make_queries(docs: list[dict]) -> list[dict]:
    by_id = {d["id"]: d for d in docs}
    queries: list[dict] = []
    used: set[str] = set()

    # 1. exact identifier lookups: backticked tokens in 3..25 documents
    ident_docs: dict[str, list[str]] = {}
    for d in docs:
        for tok in set(IDENT_RE.findall(d["text"])):
            ident_docs.setdefault(tok, []).append(d["id"])
    ident_picks = [
        (tok, ids)
        for tok, ids in sorted(ident_docs.items())
        if 3 <= len(ids) <= 25 and any(c.isalpha() for c in tok) and len(tok) >= 6
        and not PATH_RE.fullmatch(f"`{tok}`" ) is None
    ]
    # deterministic spread: take every k-th pick
    step = max(1, len(ident_picks) // 60)
    for tok, ids in ident_picks[::step][:60]:
        if tok in used:
            continue
        used.add(tok)
        grades = {i: 2 for i in ids}
        for d in docs:
            if d["id"] not in grades and tok in d["text"]:
                grades[d["id"]] = 1
        queries.append(
            {
                "id": f"X{len(queries) + 1:03d}",
                "subset": "exact_identifier",
                "query": tok,
                "grades": grades,
                "anchor": ids[0],
                "note": f"backticked identifier in {len(ids)} document(s)",
            }
        )

    # 2. code-path queries
    path_docs: dict[str, list[str]] = {}
    for d in docs:
        for tok in set(PATH_RE.findall(d["text"])):
            path_docs.setdefault(tok, []).append(d["id"])
    path_picks = [
        (tok, ids) for tok, ids in sorted(path_docs.items()) if 2 <= len(ids) <= 40
    ]
    step = max(1, len(path_picks) // 40)
    for tok, ids in path_picks[::step][:40]:
        grades = {i: 2 for i in ids}
        queries.append(
            {
                "id": f"P{len([q for q in queries if q['subset'] == 'code_path']) + 1:03d}",
                "subset": "code_path",
                "query": tok,
                "grades": grades,
                "anchor": ids[0],
                "note": f"code path in {len(ids)} documents",
            }
        )

    # 3. title questions (natural language, one per document, deterministic spread)
    templates = [
        "What does the document {title} record?",
        "How does {title} work?",
        "Summary of {title}",
        "Which numbers did {title} measure?",
    ]
    title_docs = sorted(docs, key=lambda d: d["id"])
    eligible = [d for d in title_docs if d["title"] and len(d["title"]) <= 120]
    step = max(1, len(eligible) // 66)
    picked = eligible[::step][:66]
    for k, d in enumerate(picked):
        title = re.sub(r"\s+—.*$", "", d["title"])
        words = content_words(title)
        grades = {d["id"]: 2}
        if words:
            for other in docs:
                if other["id"] == d["id"]:
                    continue
                ow = set(content_words(other["title"]))
                if sum(1 for w in words if w in ow) >= 2:
                    grades[other["id"]] = 1
        q = templates[k % len(templates)].format(title=title)
        queries.append(
            {
                "id": f"T{k + 1:03d}",
                "subset": "title_question",
                "query": q,
                "grades": grades,
                "anchor": d["id"],
                "note": "title-derived question",
            }
        )

    # 4. keyphrase questions from the body of long documents
    longest = sorted(docs, key=lambda d: len(d["text"]), reverse=True)[:30]
    for k, d in enumerate(longest):
        body = d["text"]
        # first substantial sentence after the heading
        m = re.search(r"\n\n([A-Z][^\n]{60,400}?\.)\s", body)
        sentence = m.group(1) if m else d["title"]
        words = content_words(sentence)[:6]
        if len(words) < 3:
            words = content_words(d["title"])[:5]
        phr = " ".join(words[:5]) if words else re.sub(r"\W+", " ", d["title"]).strip()
        grades = {d["id"]: 2}
        for other in docs:
            if other["id"] == d["id"]:
                continue
            ow = set(content_words(other["title"] + " " + other["text"][:4000]))
            if words and sum(1 for w in words if w in ow) >= max(3, len(words) - 1):
                grades[other["id"]] = 1
        queries.append(
            {
                "id": f"L{k + 1:03d}",
                "subset": "long_document",
                "query": phr,
                "grades": grades,
                "anchor": d["id"],
                "note": f"keyphrase from a long document ({len(d['text'])} chars)",
            }
        )

    # 5. multilingual slice: hand-written queries mapped to a known document
    multi = [
        ("résultats du réglage des modèles sur cette machine", "MODEL-TUNING-RESULTS.md"),
        ("magasin de réponses partagé entre pairs", "ANSWER-STORE-RESULTS.md"),
        ("session distante sur un pair avec un bail", "SRV-CPU-RESULTS.md"),
        ("passation de capacité à un troisième pair", "HANDOFF-RESULTS.md"),
        ("Modellabstimmung auf diesem Rechner — Messungen", "MODEL-TUNING-RESULTS.md"),
        ("Antwortspeicher für identische Anfragen", "ANSWER-STORE-RESULTS.md"),
        ("Ergebnisse des Semantik-Gates", "M3.md"),
        ("resultados del ajuste de modelos en esta máquina", "MODEL-TUNING-RESULTS.md"),
        ("sesión remota en un par con concesión", "SRV-CPU-RESULTS.md"),
        ("almacén de respuestas fijadas", "ANSWER-STORE-RESULTS.md"),
        ("risultati della calibrazione dei modelli", "MODEL-TUNING-RESULTS.md"),
        ("sessione remota su un peer", "SRV-CPU-RESULTS.md"),
        ("resultados do ajuste de modelos", "MODEL-TUNING-RESULTS.md"),
        ("sessão remota num par com concessão", "SRV-CPU-RESULTS.md"),
        ("resultaten van het meten van het coderingshek", "M3.5.md"),
        ("overdracht van een mogelijkheid aan een derde knooppunt", "HANDOFF-RESULTS.md"),
    ]
    suffix_keys = ("MODEL-TUNING-RESULTS.md", "ANSWER-STORE-RESULTS.md", "SRV-CPU-RESULTS.md",
                   "HANDOFF-RESULTS.md", "M3.md")
    for k, (phrase, anchor_name) in enumerate(multi):
        target = None
        for d in docs:
            if d["id"].endswith(anchor_name):
                target = d
                break
        if target is None:
            continue
        grades = {target["id"]: 2}
        # grade 1: other docs that mention the same result family name
        family = anchor_name.replace(".md", "")
        for d in docs:
            if d["id"] != target["id"] and family in d["text"]:
                grades[d["id"]] = 1
        queries.append(
            {
                "id": f"M{k + 1:03d}",
                "subset": "multilingual",
                "query": phrase,
                "grades": grades,
                "anchor": target["id"],
                "note": f"hand-written query in another language → {target['id']}",
            }
        )
    return queries


def main() -> int:
    docs = load_docs()
    queries = make_queries(docs)
    # sanity: every anchor exists; grades non-empty; unique ids
    ids = set()
    for q in queries:
        assert q["id"] not in ids, q["id"]
        ids.add(q["id"])
        assert q["grades"], q["id"]
        assert any(g >= 1 for g in q["grades"].values())
        assert all(v in {1, 2} for v in q["grades"].values())
    corpus_path = OUT / "corpus.jsonl"
    queries_path = OUT / "queries.jsonl"
    # write docs in sorted order for a stable freeze
    docs_sorted = sorted(docs, key=lambda d: d["id"])
    corpus_path.write_text(
        "".join(json.dumps(d, ensure_ascii=False) + "\n" for d in docs_sorted),
        encoding="utf-8",
    )
    queries_path.write_text(
        "".join(json.dumps(q, ensure_ascii=False) + "\n" for q in queries),
        encoding="utf-8",
    )
    subsets = Counter(q["subset"] for q in queries)
    manifest = {
        "frozen": "2027-01-01",
        "order": "ORD-212 (T216) embedder evaluation",
        "corpus": {
            "file": "corpus.jsonl",
            "sha256": hashlib.sha256(corpus_path.read_bytes()).hexdigest(),
            "docs": len(docs_sorted),
            "chars": sum(len(d["text"]) for d in docs_sorted),
            "globs": CORPUS_GLOBS,
        },
        "queries": {
            "file": "queries.jsonl",
            "sha256": hashlib.sha256(queries_path.read_bytes()).hexdigest(),
            "count": len(queries),
            "subsets": dict(sorted(subsets.items())),
        },
        "grading": "2 = anchor document; 1 = shares identifier/path or >=2 distinctive title words",
    }
    (OUT / "MANIFEST.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(manifest, indent=2))
    if len(queries) < 200:
        print("ERROR: fewer than 200 queries", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
