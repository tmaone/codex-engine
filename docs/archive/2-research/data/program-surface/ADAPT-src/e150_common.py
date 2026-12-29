"""Shared reader for the R26 150-doc program-surface eval.

Decode a dataset doc to the text a model is shown: decompress .gz/.bz2/.xz/.zst,
render roff man pages with mandoc (overstrike stripped), fall back to raw text with
roff overstrike collapsed. Help/sub captures are stored text.
"""
import bz2, gzip, json, lzma, os, re, subprocess

ROOT = "/Users/mds/codex-engine/"
SURF = ROOT + "docs/2-research/data/program-surface/"
OPT_RE = re.compile(r"(?<![-\w])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![-\w])")
WINDOW = 12000
SET = SURF + "EVAL-set-150.jsonl"


def read_text(p):
    """Decompress + strip roff overstrike (dataset-harness read_text, with .zst)."""
    b = open(p, "rb").read()
    if p.endswith(".gz"):
        b = gzip.decompress(b)
    elif p.endswith(".bz2"):
        b = bz2.decompress(b)
    elif p.endswith(".xz"):
        b = lzma.decompress(b)
    elif p.endswith(".zst"):
        try:
            import zstandard
            b = zstandard.ZstdDecompressor().decompress(b, max_output_size=8 << 20)
        except Exception:
            return ""
    t = b.decode("utf-8", "replace")
    return re.sub(r"(.)\x08\1", r"\1", t)


def render_roff(t):
    try:
        o = subprocess.run(["mandoc", "-T", "utf8", "-O", "width=80"],
                           input=t.encode("utf-8", "replace"), capture_output=True, timeout=20)
        s = o.stdout.decode("utf-8", "replace")
        s = re.sub(r".\x08", "", s)
        return s if len(s.strip()) > 50 else None
    except Exception:
        return None


_SNAP = None


def snapshot():
    """Pinned decoded texts (id -> (text, source)); the data tree changed mid-run."""
    global _SNAP
    if _SNAP is None:
        _SNAP = {}
        p = os.path.join(os.path.dirname(os.path.abspath(__file__)), "snapshot-texts.jsonl")
        if os.path.exists(p):
            for l in open(p):
                r = json.loads(l)
                _SNAP[r["id"]] = (r["text"], r["text_source"])
    return _SNAP


def doc_text(row):
    """(full_text, source) for a set record; snapshot first, else decode from path."""
    s = snapshot().get(row.get("id"))
    if s:
        return s
    t = read_text(ROOT + row["path"])
    if row["kind"] == "man" and row["path"].split("/man/")[-1].split("/")[0].startswith("man"):
        r = render_roff(t)
        if r:
            return r, "rendered"
    return t, "raw"


def candidates(text):
    return sorted(set(m.group(1) for m in OPT_RE.finditer(text)))


def load_set(path=None):
    return [json.loads(l) for l in open(path or SET)]
