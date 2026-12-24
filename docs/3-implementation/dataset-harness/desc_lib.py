"""desc_lib.py — shared deterministic pieces for the description prototype (hook D-description, 2-R30).

Decoding (man = mandoc-rendered UTF-8, help/sub = stored text), roff overstrike,
section/paragraph extraction, sentence spans with offsets, option-name and
support scoring. No model, no network.
"""
import bz2, gzip, json, lzma, os, re, subprocess

ROOT = "/Users/mds/codex-engine/"
SURF = ROOT + "docs/2-research/data/program-surface/"
OPT_RE = re.compile(r"(?<![-_\w])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z0-9])(?![-_\w])")
WINDOW = 12000
WORD_RE = re.compile(r"[A-Za-z0-9][A-Za-z0-9'’._/-]*")
NUM_RE = re.compile(r"(?<![\w.])\d[\d,.]*\d|\d")

STOP = set("""a an the and or of to in on for with from by as at is are was were be been being it its
this that these those which who whom whose what when where why how not no nor but if then than so
such into onto over under about above below up down out off again further once here there all any
both each few more most other some own same too very can will just should now also may might must
shall do does did done have has had having you your yours we our ours they them their he she his her
i me my one two use used uses using via per""".split())

# section headings that are eligible for the expanded deterministic extractive selection (protocol 23 §2.3)
ELIGIBLE_MAN = ["DESCRIPTION", "OPTIONS", "ENVIRONMENT", "FILES", "EXIT STATUS", "NOTES", "EXAMPLES",
                "OPERANDS", "COMMANDS", "ARGUMENTS", "DIAGNOSTICS", "RETURN VALUE"]
SKIP_MAN = ["SEE ALSO", "HISTORY", "AUTHORS", "COPYRIGHT", "LICENSE", "BUGS", "REPORTING BUGS",
            "ACKNOWLEDGEMENTS", "REFERENCES", "STANDARDS", "AVAILABILITY", "COLOPHON"]


# ---------------------------------------------------------------- decoding
def read_text(p):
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
    t = re.sub(r"(.)\x08\1", r"\1", t)      # bold overstrike X\bX
    return re.sub(r".\x08", "", t)          # underline overstrike _\bX -> X


def render_roff(t):
    try:
        o = subprocess.run(["mandoc", "-T", "utf8", "-O", "width=80"],
                           input=t.encode("utf-8", "replace"), capture_output=True, timeout=20)
        s = o.stdout.decode("utf-8", "replace")
        s = re.sub(r".\x08", "", s)
        return s if len(s.strip()) > 50 else None
    except Exception:
        return None


def doc_text(kind, relpath):
    """(full text, source). Man pages are mandoc-rendered; help/sub are stored text."""
    t = read_text(ROOT + relpath)
    if kind == "man":
        r = render_roff(t)
        if r:
            return r, "rendered"
    return t, "raw"


# ---------------------------------------------------------------- words / sentences
def words(t):
    return WORD_RE.findall(t or "")


def n_words(t):
    return len(words(t))


HEAD_RE = re.compile(r"^(?:\(?[A-Z0-9][A-Z0-9 ,/&()'’.\-]*\)?)$")
KNOWN = set("""NAME SYNOPSIS SYNOPSYS DESCRIPTION OPTIONS OPTION ENVIRONMENT FILES NOTES EXAMPLE EXAMPLES
OPERANDS COMMANDS ARGUMENTS DIAGNOSTICS HISTORY AUTHORS AUTHOR COPYRIGHT LICENSE BUGS ACKNOWLEDGEMENTS
ACKNOWLEDGMENTS REFERENCES STANDARDS AVAILABILITY COLOPHON SECURITY OUTPUT""".split()) | {
    "EXIT STATUS", "SEE ALSO", "RETURN VALUE", "REPORTING BUGS"}


def norm_ws(s):
    return " ".join(s.split())


def norm_with_map(doc, s, e):
    """Collapse whitespace in doc[s:e]; return (norm_text, pos) with pos[i] = doc offset."""
    out, pos = [], []
    i = s
    while i < e and doc[i].isspace():
        i += 1
    while i < e:
        pos.append(i)
        if doc[i].isspace():
            out.append(" ")
            while i < e and doc[i].isspace():
                i += 1
        else:
            out.append(doc[i])
            i += 1
    pos.append(min(i, e))
    return "".join(out), pos


def split_sections(text):
    """[(name, line_start, line_end)] for man pages rendered by mandoc (uppercase headings at col 0)."""
    lines = text.split("\n")
    offs, acc = [], 0
    for l in lines:
        offs.append(acc)
        acc += len(l) + 1
    heads = []
    for i, l in enumerate(lines):
        s = l.strip()
        if not s or l[:1].isspace() or len(s) < 3 or len(s) > 40:
            continue
        up = norm_ws(s).upper()
        if up in KNOWN:
            heads.append((i, up))
            continue
        if not HEAD_RE.match(s):
            continue
        if not re.search(r"[A-Z]", s):
            continue
        heads.append((i, up))
    out = []
    for k, (i, name) in enumerate(heads):
        start = offs[i] + len(lines[i]) + 1
        end = offs[heads[k + 1][0]] if k + 1 < len(heads) else len(text)
        out.append((name, start, end))
    return out


def paragraphs(text, s, e):
    """Blank-line separated blocks in text[s:e] -> [(start, end)] doc offsets."""
    out = []
    i = s
    while i < e:
        while i < e and text[i] in "\n\r":
            i += 1
        j = i
        while j < e and not (text[j] == "\n" and (j + 1 >= e or text[j + 1] in "\n\r")):
            j += 1
        if j > i:
            out.append((i, min(j, e)))
        i = j + 1
    return out


def is_option_entry(par):
    return bool(re.match(r"^-[A-Za-z0-9]", par.strip()))


def is_leadin(par):
    p = par.strip()
    return p.endswith(":") and len(p.split()) <= 14


def is_headingish(par):
    p = par.strip()
    return len(p) <= 40 and bool(re.match(r"^[A-Z][A-Za-z0-9 ,/&()'’.:-]*$", p)) and not p.endswith(".") and len(p.split()) <= 6


def prose_paragraphs(text, s, e):
    """Paragraph slices (abs offsets) of prose inside [s, e), skipping option entries, lead-ins, headings."""
    out = []
    for a, b in paragraphs(text, s, e):
        par = norm_ws(text[a:b])
        if len(par.split()) < 4:
            continue
        if is_option_entry(par) or is_leadin(par) or is_headingish(par):
            continue
        if not re.search(r"[a-z]{3}", par):
            continue
        out.append((a, b))
    return out


SENT_END = re.compile(r"[.!?][\"'’)\]]*(?=\s|$)")
ABBR = set("e.g i.e etc vs cf fig eq no vol pp mr mrs ms dr st al".split())


def sentence_spans(text):
    """Split text into sentences; returns [(start, end)] char offsets into text."""
    spans = []
    n = len(text)
    start = 0
    for m in SENT_END.finditer(text):
        end = m.end()
        rest = text[end:end + 3].lstrip(" \"'’([")
        if not rest:
            continue
        if not (rest[0].isupper() or rest[0].isdigit() or rest[0] in "\"'(“"):
            continue
        # abbreviation guard: last word before the stop
        w = re.search(r"([A-Za-z.]+)[.!?][\"'’)\]]*$", text[start:end])
        if w:
            wl = w.group(1).lower()
            if wl in ABBR or len(wl) == 1:
                continue
        seg = text[start:end].strip()
        if seg:
            spans.append((start + len(text[start:end]) - len(text[start:end].lstrip()), end))
        start = end
        while start < n and text[start].isspace():
            start += 1
    seg = text[start:].strip()
    if seg:
        s0 = start + (len(text[start:]) - len(text[start:].lstrip()))
        spans.append((s0, n))
    return spans


def sentence_spans_text(t):
    return [(t[a:b], a, b) for a, b in sentence_spans(t)]


# ---------------------------------------------------------------- option names
def option_names(text):
    return sorted(set(m.group(1) for m in OPT_RE.finditer(text or "")))


def option_coverage(text, doc_opts):
    if not doc_opts:
        return None
    got = set(OPT_RE.findall(text or ""))
    return round(len(got & set(doc_opts)) / len(set(doc_opts)), 3)


IN_RE = re.compile(r"\b(read|reads|reading|input|inputs|stdin|accepts?|takes?|operand|operands|argument|arguments|given|supplied)\b", re.I)
OUT_RE = re.compile(r"\b(writ(?:e|es|ing|ten)|output|outputs|stdout|prints?|printing|displays?|displays?|produc(?:e|es|ing)|emits?|generates?|returns?|reports?|prints?)\b", re.I)


def io_statements(text):
    """Deterministic presence of statements about inputs and outputs (sentence-level regex)."""
    nin = nout = 0
    for s, _, _ in sentence_spans_text(text or ""):
        if IN_RE.search(s):
            nin += 1
        if OUT_RE.search(s):
            nout += 1
    return {"input_sentences": nin, "output_sentences": nout, "has_input": nin > 0, "has_output": nout > 0}


# ---------------------------------------------------------------- support
def toks_lower(text):
    return [w.lower() for w in WORD_RE.findall(text or "")]


def content_tokens(text):
    return [t for t in toks_lower(text) if len(t) >= 4 and t not in STOP and re.search(r"[a-z]", t)]


def _stem_forms(t):
    out = {t}
    for suf, rep in (("ies", "y"), ("es", ""), ("s", ""), ("ed", ""), ("ing", ""), ("d", "")):
        if t.endswith(suf) and len(t) - len(suf) >= 3:
            out.add(t[: -len(suf)] + rep)
            if suf in ("ed", "ing"):
                out.add(t[: -len(suf)])
    return out


def support_variants(text, doc_text_lower_tokens):
    return None


def sentence_support(sent, doc_tokset, doc_tokset_stem):
    ct = content_tokens(sent)
    if not ct:
        return None      # no content tokens: nothing to check
    hit = sum(1 for t in ct if t in doc_tokset)
    hit_l = sum(1 for t in ct if any(f in doc_tokset_stem for f in _stem_forms(t)))
    return {"n": len(ct), "strict": hit / len(ct), "loose": hit_l / len(ct)}


def token_sets(text):
    tl = set(toks_lower(text))
    stem = set()
    for t in tl:
        stem |= _stem_forms(t)
    return tl, stem


def invented_names(text, doc_opts, doc_text_tokens, doc_text=None):
    """Option-like tokens in the generated text that do not occur in the document text at all.

    Closed-world test as in 2-R26: the token must be a substring of the document text (so `-T`
    inside `-Tpdf` counts as present); the option-name set is checked too."""
    inv = []
    doc_low = (doc_text or "")
    for m in OPT_RE.finditer(text or ""):
        t = m.group(1)
        if t in doc_text_tokens or t in set(doc_opts):
            continue
        if doc_low and t in doc_low:
            continue
        inv.append(t)
    return sorted(set(inv))


def invented_numbers(text, doc_text_tokens, doc_text=None):
    """Numeric claims (>= 2 chars) that do not occur in the document text at all (substring)."""
    inv = []
    doc_low = (doc_text or "").lower()
    for m in NUM_RE.finditer(text or ""):
        t = m.group(0)
        if len(t) < 2 and "." not in t:
            continue
        if t in doc_text_tokens or (doc_low and t.lower() in doc_low):
            continue
        inv.append(t)
    return sorted(set(inv))


# ---------------------------------------------------------------- repetitiveness
def repeat_stats(text):
    w = [x.lower() for x in words(text)]
    n = len(w)
    if n < 10:
        return {"words": n, "rep5_rate": None, "dup_sentence_rate": None}
    grams = [tuple(w[i:i + 5]) for i in range(n - 4)]
    rep = len(grams) - len(set(grams))
    sents = [norm_ws(s).lower() for s, _, _ in sentence_spans_text(text)]
    dup = (len(sents) - len(set(sents))) / len(sents) if sents else None
    return {"words": n, "rep5_rate": round(rep / len(grams), 3),
            "dup_sentence_rate": None if dup is None else round(dup, 3)}


def mean_sentence_len(text):
    sl = [len(words(s)) for s, _, _ in sentence_spans_text(text)]
    if not sl:
        return None
    return round(sum(sl) / len(sl), 1)
