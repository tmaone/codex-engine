"""Shared doc-text reader for the R25 program-surface model eval."""
import bz2, gzip, json, re, subprocess

ROOT = "/Users/mds/codex-engine/"
SURF = ROOT + "docs/2-research/data/program-surface/"
OPT_RE = re.compile(r"(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])")
WINDOW = 6000


def raw_bytes(p):
    b = open(ROOT + p, "rb").read()
    return b


def decode(p):
    b = raw_bytes(p)
    if p.endswith(".gz"):
        b = gzip.decompress(b)
    elif p.endswith(".bz2"):
        b = bz2.decompress(b)
    return b.decode("utf-8", "replace")


def render_roff(t):
    try:
        o = subprocess.run(["mandoc", "-T", "utf8", "-O", "width=80"],
                           input=t.encode("utf-8", "replace"), capture_output=True, timeout=20)
        s = o.stdout.decode("utf-8", "replace")
        s = re.sub(r".\x08", "", s)          # strip overstrike bold/underline
        return s if len(s.strip()) > 50 else None
    except Exception:
        return None


def doc_text(row):
    """Full text the model's window is cut from; (full, text_source)."""
    t = decode(row["path"])
    if row["kind"] == "man":
        r = render_roff(t)
        if r:
            return r, "rendered"
        return t, "raw"
    return t, "raw"


def candidates(text):
    return sorted(set(m.group(1) for m in OPT_RE.finditer(text)))


def load_set():
    return [json.loads(l) for l in open(SURF + "EVAL-set.jsonl")]
