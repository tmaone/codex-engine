#!/usr/bin/env python3
"""lingual/anchors.py — anchor texts for the gate (protocol 26 §4: what the prompt is shown).

The append-only card store keeps, per field, a provenance span (file + line range) into the
captured program surface (`data/programs/<snapshot>/…`).  This module turns a span back into the
anchor quote the gate scores against (the same read as `probes/lingual/vendor.py`, 2-R44) and
builds the 12k-char document window for `card.description`.
"""
from __future__ import annotations

import json
import os
import re
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CARD_ROOT = os.path.join(REPO, "data", "cards")
PROG_ROOT = os.path.join(REPO, "data", "programs")
DOC_ROOT = os.path.join(REPO, "data", "docs")
for _p in (os.path.join(REPO, "probes", "graph"),):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import roff  # noqa: E402

WINDOW_CHARS = 12000
FAMILY_DIR = {"macos": "macos-27.3", "ubuntu": "ubuntu-26.04", "debian": "debian-13",
              "arch": "arch", "fedora": "fedora-45", "gentoo": "gentoo", "alpine": "alpine-3.24",
              "opensuse": "opensuse-tumbleweed", "nixos": "nixos-26.11", "nixos-system": "nixos-26.11"}


def snapshots() -> dict:
    """family short name -> snapshot directory under data/cards (latest on disk)."""
    out = {}
    if not os.path.isdir(CARD_ROOT):
        return out
    for d in sorted(os.listdir(CARD_ROOT)):
        if not os.path.isdir(os.path.join(CARD_ROOT, d)) or d.startswith("_"):
            continue
        fam = d.split("-arm64")[0]
        out[fam] = d
    return out


def card_path(snap: str, program: str) -> str | None:
    p = os.path.join(CARD_ROOT, snap, program, "card.json")
    return p if os.path.exists(p) else None


def read_span(snap: str, file: str, a: int, b: int) -> str:
    """Text of a provenance span (man pages rendered through roff, other captures line-sliced)."""
    path = os.path.join(PROG_ROOT, snap, file)
    if not os.path.exists(path):
        return ""
    if "/man/" in file or file.startswith("man/"):
        try:
            pg = roff.ManPage(roff.read_text(path), path=path)
            t, _ = pg.render(a, b)
            return re.sub(r"\s+", " ", t).strip()
        except Exception:
            return ""
    lines = roff.read_text(path).splitlines()
    return re.sub(r"\s+", " ", " ".join(lines[max(0, a - 1):b])).strip()


def source_quote(snap: str, file: str, a: int, b: int, min_chars: int = 60) -> tuple[str, int]:
    """The span, extended into the following lines while it is a bare header (2-R44 rule)."""
    q = read_span(snap, file, a, b)
    if len(q) < min_chars:
        q2 = read_span(snap, file, a, b + 4)
        if len(q2) > len(q):
            return q2, b + 4
    return q, b


def option_anchor(card: dict, snap: str, form: str | None = None) -> dict | None:
    """Longest man span of an option (else the longest source), as the option anchor."""
    for o in (card.get("options", {}).get("value") or []):
        if form and not any(f.get("form") == form for f in (o.get("forms") or [])):
            continue
        anchors = []
        for s in (o.get("provenance") or {}).get("sources") or []:
            q, b2 = source_quote(snap, s["file"], s["span"][0], s["span"][1])
            if q:
                anchors.append({"kind": s.get("kind"), "file": s["file"], "span": [s["span"][0], b2],
                                "sha256": s.get("sha256"), "quote": q[:1400]})
        if not anchors:
            return None
        anchors.sort(key=lambda a: (0 if a.get("kind") == "man" else 1, -len(a["quote"])))
        return anchors[0]
    return None


def field_anchor(rec: dict, snap: str) -> dict | None:
    """Anchor for an env var / config file record from its own provenance sources."""
    anchors = []
    for s in (rec.get("provenance") or {}).get("sources") or []:
        q, b2 = source_quote(snap, s["file"], s["span"][0], s["span"][1], min_chars=40)
        if q:
            anchors.append({"kind": s.get("kind"), "file": s["file"], "span": [s["span"][0], b2],
                            "sha256": s.get("sha256"), "quote": q[:1400]})
    if not anchors:
        return None
    anchors.sort(key=lambda a: (0 if a.get("kind") == "man" else 1, -len(a["quote"])))
    return anchors[0]


def doc_window_text(card: dict, snap: str, name: str, max_chars: int = WINDOW_CHARS) -> dict:
    """The P-desc-card document window exactly as the 2-R40/2-R42 runs built it: the card's primary
    documentation source through `desc_lib.doc_text` (mandoc -T utf8 for man pages), first 12,000
    chars.  Falls back to `doc_window` (roff render + DESCRIPTION) when the source is missing."""
    srcs = ((card.get("description") or {}).get("provenance") or {}).get("sources") or []
    if srcs:
        s = srcs[0]
        rel = os.path.join("data", "programs", snap, s["file"])
        full = os.path.join(REPO, rel)
        if os.path.exists(full):
            sys.path.insert(0, os.path.join(REPO, "eval"))
            import desc_lib as DL  # noqa: E402
            txt, how = DL.doc_text(s.get("kind") or "man", rel)
            if txt:
                return {"kind": "document-window", "file": s["file"], "how": how,
                        "quote": txt[:max_chars], "chars_full": len(txt)}
    w = doc_window(card, snap, name, max_chars)
    w["how"] = "roff-fallback"
    return w


def doc_window(card: dict, snap: str, name: str, max_chars: int = WINDOW_CHARS) -> dict:
    """The P-desc-card document window: the man page rendered, with the DESCRIPTION section first."""
    doc = (card.get("description", {}).get("value", {}) or {}).get("text") or ""
    srcs = ((card.get("description") or {}).get("provenance") or {}).get("sources") or []
    rel = srcs[0]["file"] if srcs else ""
    mpath = os.path.join(PROG_ROOT, snap, rel) if rel else ""
    if rel and os.path.exists(mpath) and "/man/" in rel:
        t = roff.read_text(mpath)
        pg = roff.ManPage(t, nm=name, path=mpath)
        txt, _ = pg.render(1, len(pg.lines))
        if len(txt) > len(doc):
            doc = txt
            for secname in ("DESCRIPTION", "SYNOPSIS"):
                s = pg.section(secname)
                if s:
                    t2, _ = pg.render(*s)
                    if len(t2) > 400:
                        doc = t2 + "\n\n" + doc
                        break
    return {"kind": "document-window", "file": rel, "quote": doc[:max_chars]}
