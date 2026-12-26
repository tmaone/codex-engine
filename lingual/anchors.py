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


# --------------------------------------------------------------------------- block anchors (2-R69)
# The provenance span of a card env/config record is the line range the card parser matched: often
# one wrapped line, sometimes starting mid-sentence (2-R68 §6).  The block anchor is the man page's
# ENVIRONMENT / FILES entry itself — the tag line and its whole paragraph — located in the roff
# block table of the same page, so the gate scores against the complete block and the span is exact.
ENV_SECTIONS = ("ENVIRONMENT",)
CFG_SECTIONS = ("FILES", "CONFIGURATION FILES", "FILES AND CONFIGURATION")


def _tag_candidates(tag: str) -> list[str]:
    """Normalised names of a block tag: 'EDITOR, VISUAL' -> ['editor', 'visual']; '$FOO' -> 'foo'."""
    t = re.sub(r"\(.*?\)", " ", tag or "")
    t = t.replace("$", " ").replace("{", " ").replace("}", " ")
    out = []
    for part in re.split(r"[,;]|\band\b|\s+", t):
        p = part.strip().strip("'\"").strip("/").lower()
        if p and p not in out:
            out.append(p)
    return out


def _target_norm(target: str) -> str:
    t = (target or "").strip().strip("'\"").lower()
    return t.replace("$", "").strip("/")


def _clean_text(s: str) -> str:
    """Drop the roff residue the renderer leaves in a few pages (\\:, \\*(Aq, \\*(lq/\\*(rq)."""
    s = (s or "").replace("\\:", "").replace("\\*(Aq", "'").replace("\\*(aq", "'")
    s = s.replace("\\*(lq", '"').replace("\\*(rq", '"').replace("\\*(Lq", '"').replace("\\*(Rq", '"')
    return re.sub(r"\s+", " ", s).strip()


def _clean_title(title: str) -> str:
    """NAME line, unless the page rendered macro residue into it (groff's generated pages)."""
    t = _clean_text(title)
    if not t or len(t) > 80 or re.search(r"\\n\[|\*groff|do-fallback|\$1|\$2", t):
        return ""
    return t


def _block_matches(tag: str, target: str) -> int:
    """0 = no match, 1 = loose (suffix/basename), 2 = exact tag word."""
    tn = _target_norm(target)
    if not tn:
        return 0
    cands = _tag_candidates(tag)
    best = 0
    for c in cands:
        if c == tn or c == tn.replace("/", ""):
            return 2
        if tn.endswith("/" + c) or c.endswith("/" + tn) or tn.endswith(c) or c.endswith(tn):
            best = max(best, 1)
        elif c.split("/")[-1] == tn.split("/")[-1] and "/" in tn + c:
            best = max(best, 1)
    return best


def field_block_anchor(rec: dict, snap: str, kind: str) -> dict | None:
    """Anchor for an env var / config file record = the page's ENVIRONMENT / FILES block for it.

    Returns the anchor dict (kind 'man-block', file, exact span [tag_start, body_end], sha256,
    quote = NAME line + tag + paragraph) or None when no man page block matches (help-text records
    keep `field_anchor`)."""
    target = rec.get("name") if kind == "env_var" else rec.get("path")
    if not target:
        return None
    secs = ENV_SECTIONS if kind == "env_var" else CFG_SECTIONS
    srcs = sorted(((rec.get("provenance") or {}).get("sources") or []),
                  key=lambda s: (0 if "man/" in (s.get("file") or "") else 1))
    for s in srcs:
        rel = s.get("file") or ""
        if "man/" not in rel:
            continue
        path = os.path.join(PROG_ROOT, snap, rel)
        if not os.path.exists(path):
            continue
        try:
            pg = roff.ManPage(roff.read_text(path), path=path)
        except Exception:
            continue
        hits = []
        for sec in secs:
            if not pg.section(sec):
                continue
            for b in pg.blocks:
                if b.get("section") != sec.upper():
                    continue
                tag = pg.block_tag(b) if hasattr(pg, "block_tag") else re.sub(
                    r"\s+", " ", pg.render(b["tag_start"], b["tag_end"])[0]).strip()
                m = _block_matches(tag, target)
                if m:
                    hits.append((m, sec, b, tag))
        if not hits:
            # second pass: the record's provenance span is a line range; take the whole block that
            # contains it (the paragraph the fragment came from), exact span = that block.
            spans = [x.get("span") for x in ((rec.get("provenance") or {}).get("sources") or [])
                     if (x.get("file") or "") == rel and x.get("span")]
            if spans:
                a, b = spans[0][0], spans[0][1]
                cov = [x for x in pg.blocks if x["tag_start"] <= b and x["body_end"] >= a]
                if cov:
                    cov.sort(key=lambda x: (x["body_end"] - x["tag_start"]))
                    blk = cov[0]
                    tag = pg.block_tag(blk)
                    hits.append((0, blk.get("section") or "", blk, tag))
        if not hits:
            continue
        hits.sort(key=lambda x: (-x[0], len(x[3])))
        _, sec, b, tag = hits[0]
        body, _ = pg.render(b["body_start"], b["body_end"])
        body = re.sub(r"\s+", " ", body).strip()
        if not body:
            continue
        title, _ = pg.name_line()
        title = _clean_title(title)
        head = _clean_text(f"{tag} {body}".strip() if tag else body)
        quote = f"{title}\n{head}" if title else head
        return {"kind": "man-block", "file": rel, "span": [b["tag_start"], b["body_end"]],
                "sha256": s.get("sha256"), "section": sec, "quote": quote[:1400],
                "chars": len(quote), "match": hits[0][0]}
    return None


def field_para_anchor(rec: dict, snap: str) -> dict | None:
    """Fallback anchor for a record with no matching ENVIRONMENT/FILES block: the provenance span
    completed to its sentence end (the span is often one wrapped line that stops mid-sentence)."""
    anchors = []
    for s in (rec.get("provenance") or {}).get("sources") or []:
        f = s.get("file") or ""
        a, b = (s.get("span") or [0, 0])[:2]
        if not f or not b:
            continue
        q0 = read_span(snap, f, a, b)
        if not q0:
            continue
        b2 = b
        if ("man/" in f) and not re.search(r"[.!?:]['\")\]]?\s*$", q0):
            # extend until the sentence that contains the span ends
            for extra in (4, 8):
                qx = read_span(snap, f, a, b + extra)
                m = re.search(r"[.!?][\"')\]]?(?:\s|$)", qx[max(0, len(q0) - 2):])
                if m:
                    q0 = qx[:max(0, len(q0) - 2) + m.end()].strip()
                    b2 = b + extra
                    break
                q0 = qx
                b2 = b + extra
        anchors.append({"kind": s.get("kind"), "file": f, "span": [a, b2], "sha256": s.get("sha256"),
                        "quote": _clean_text(q0)[:1400]})
    if not anchors:
        return None
    anchors.sort(key=lambda x: (0 if x.get("kind") == "man" else 1, -len(x["quote"])))
    return anchors[0]


def env_or_cfg_anchor(rec: dict, snap: str, kind: str) -> dict | None:
    """Strong anchor first (the ENVIRONMENT / FILES block), then the span completed to its
    sentence, then the 2-R44 span (2-R68)."""
    return (field_block_anchor(rec, snap, kind) or field_para_anchor(rec, snap)
            or field_anchor(rec, snap))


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
