#!/usr/bin/env python3
"""roff / mdoc reader for the graph prototype (F1).

Deterministic, stdlib only. Reads a man page (mdoc or man(7)) and returns
- the section map (Sh / SH),
- option blocks: .It tags that render to an option (mdoc) and .TP / .IP tags (man(7)),
  with the source line range of the tag and of the body,
- the NAME one-liner (.Nd in mdoc, first NAME body line otherwise),
- SYNOPSIS rendered text,
- SEE ALSO cross references (.Xr macros and name(sec) text).

Not a general roff implementation: the macros named in MACRO_SKIP / MACRO_LIT are the
ones that occur in the frozen corpus' program pages.  Parsing is line-oriented and
keeps a per-character source line map so every extracted string has a span.
"""
from __future__ import annotations

import bz2
import gzip
import lzma
import re

# ------------------------------------------------------------------ byte access
def decompress(path: str) -> bytes:
    with open(path, "rb") as f:
        raw = f.read()
    if path.endswith(".gz"):
        return gzip.decompress(raw)
    if path.endswith(".bz2"):
        return bz2.decompress(raw)
    if path.endswith(".xz"):
        return lzma.decompress(raw)
    return raw


def read_text(path: str, cap: int = 2_000_000) -> str:
    try:
        raw = decompress(path)
    except Exception:
        return ""
    txt = raw[:cap].decode("utf-8", "replace")
    return txt


# ------------------------------------------------------------------ escapes
_ESC = [
    ("\\-", "-"), ("\\&", ""), ("\\'", "'"), ("\\e", "\\"), ("\\~", " "),
    ("\\(pl", "+"), ("\\(em", "\u2014"), ("\\(en", "\u2013"), ("\\(bu", "\u2022"),
    ("\\(co", "\u00a9"), ("\\(aq", "'"), ("\\(dq", '"'), ("\\*(lq", '"'),
    ("\\*(rq", '"'), ("\\*(Lq", '"'), ("\\*(Rq", '"'),
]
_FONT = re.compile(r"\\f(?:\[[^\]]*\]|\(..|.)")
_XMAC = re.compile(r"\\X'[^']*'|\\X\"[^\"]*\"")
_FONTLESS = re.compile(r"\\(fB|fI|fP|fR|f\[[^\]]*\]|f\(..)")


def unescape(s: str) -> str:
    s = _XMAC.sub("", s)
    s = _FONT.sub("", s)
    for a, b in _ESC:
        s = s.replace(a, b)
    s = s.replace("\\,", "").replace("\\/", "").replace("\\^", "").replace("\\|", "")
    s = s.replace("\\0", " ").replace("\\ ", " ").replace("\\%", "")
    s = re.sub(r"\\\(..", "", s)
    return s


# ------------------------------------------------------------------ mdoc tag renderer
GLUE_MACROS = {"Ns", "No"}
TEXT_MACROS = {"Ar", "Ev", "Cm", "Pa", "Em", "Sy", "No", "Li", "Va", "Mt", "An",
               "Ft", "Vt", "Ic", "Dv", "Er", "Fn", "Fd", "Ad", "Cd", "Nm", "Bl", "Ta"}
QUOTE_MACROS = {"Sq": "'", "Dq": '"', "Ql": "'", "Qq": '"'}
PUNCT = {",", ".", ";", ":", ")", "]", "|", "!"}


def render_mdoc(tokens: list[str], nm: str = "") -> str:
    """Render an mdoc macro argument list (without the leading .It) to plain text.

    Fl / Fl Fl build the dashes; Ar keeps the argument placeholder; Ns glues the next
    token; Op brackets the next token; punctuation tokens attach to the previous token.
    """
    out: list[str] = []
    glue = False
    pending_open = False
    i = 0
    n = len(tokens)

    def push(tok: str, force_glue: bool | None = None):
        nonlocal glue, pending_open
        if tok == "":
            return
        g = glue if force_glue is None else force_glue
        if out and not g and tok not in PUNCT:
            out.append(" ")
        out.append(tok)
        glue = False
        if pending_open:
            out[-1] = "[" + out[-1]
            pending_open = False

    while i < n:
        t = tokens[i]
        if t == "Fl":
            if i + 1 < n and tokens[i + 1] == "Fl":
                if i + 2 < n:
                    push("--" + unescape(tokens[i + 2]))
                    i += 3
                else:
                    push("--")
                    i += 2
            elif i + 1 < n:
                push("-" + unescape(tokens[i + 1]))
                i += 2
            else:
                push("-")
                i += 1
            continue
        if t == "Ar":
            if i + 1 < n:
                push(unescape(tokens[i + 1]))
                i += 2
            else:
                push("file", force_glue=None)
                i += 1
            continue
        if t == "Nm":
            if i + 1 < n:
                push(unescape(tokens[i + 1]))
                i += 2
            else:
                push(nm or "program")
                i += 1
            continue
        if t == "Xr":
            if i + 2 < n:
                push(f"{tokens[i + 1]}({tokens[i + 2]})")
                i += 3
            elif i + 1 < n:
                push(tokens[i + 1])
                i += 2
            else:
                i += 1
            continue
        if t in GLUE_MACROS:
            glue = True
            i += 1
            continue
        if t == "Op":
            # Op brackets the rest of the argument list (mdoc callable scope)
            if i + 1 < n:
                inner = render_mdoc(tokens[i + 1:], nm)
                push("[" + inner + "]")
                i = n
            else:
                i += 1
            continue
        if t == "Oo":
            push("[")
            i += 1
            continue
        if t == "Oc":
            if out:
                out[-1] = out[-1] + "]"
            i += 1
            continue
        if t in QUOTE_MACROS:
            q = QUOTE_MACROS[t]
            if i + 1 < n:
                push(q + unescape(tokens[i + 1]) + q)
                i += 2
            else:
                i += 1
            continue
        if t in TEXT_MACROS:
            if i + 1 < n:
                push(unescape(tokens[i + 1]))
                i += 2
            else:
                i += 1
            continue
        if t in ("Bd", "Ed", "Bl", "El", "Bk", "Ek", "Sm", "Pp", "sp", "br", "Dl", "Bl",
                 "An", "Ns", "Ta", "TS", "TE", "T&", "IB", "BI", "BR", "RB", "IR", "RI"):
            i += 1
            continue
        if t in PUNCT or t == "(":
            if out:
                out.append(t)
            else:
                out.append(t)
            glue = False
            i += 1
            continue
        push(unescape(t))
        i += 1
    s = "".join(out)
    s = re.sub(r"\s+", " ", s).strip()
    s = re.sub(r"\s+([,.;:)\]}])", r"\1", s)
    s = re.sub(r"([(\[])\s+", r"\1", s)
    return s


# ------------------------------------------------------------------ man(7) tag renderer
MAN_FONT_MACROS = {"B", "I", "BR", "BI", "RB", "RI", "IB", "IR", "SM", "SB", "R", "BI"}


def render_tag_line(raw: str, nm: str = "") -> str:
    """Render one tag line of a man(7) .TP/.IP block (may be a macro line or plain text)."""
    s = raw.strip()
    if s.startswith("."):
        body = s[1:]
        parts = body.split()
        if not parts:
            return ""
        mac, args = parts[0], parts[1:]
        if mac in ("B", "I", "BI", "BR", "IB", "IR", "RB", "RI", "SM", "SB", "R"):
            return " ".join(unescape(a) for a in args).replace('"', "")
        if mac in ("Fl", "Ar", "Op", "Nm", "Xr", "Cm", "Li", "Dq", "Sq", "Ic", "Pa", "Ev"):
            return render_mdoc([mac] + args, nm)
        return unescape(" ".join(args))
    return unescape(s)


# ------------------------------------------------------------------ page model
SECTION_MACRO = re.compile(r"^\.(Sh|SH)\s+(.*)$")
SUBSECTION_MACRO = re.compile(r"^\.(Ss|SS)\s+(.*)$")
# man(7) tag macros that can carry an option header on their own line (a .TP/.TQ tag continuation)
TAG_MACRO = re.compile(r"^\.(B|I|BI|BR|IB|IR|RB|RI|SM|SB|R|Fl|Cm|Li|Sy|Op|Nm)\s")


class ManPage:
    def __init__(self, text: str, nm: str = "", path: str = ""):
        self.path = path
        self.nm = nm
        self.lines = text.splitlines()
        self.sections: dict[str, tuple[int, int]] = {}
        self.subsections: list[tuple[str, int, int]] = []
        self.blocks: list[dict] = []
        self.date = ""
        self.title = ""
        self._scan()

    # -- section map -------------------------------------------------------
    def _scan(self):
        lines = self.lines
        n = len(lines)
        heads: list[tuple[int, str]] = []
        for i, l in enumerate(lines, 1):
            m = SECTION_MACRO.match(l)
            if m:
                heads.append((i, clean_macro_arg(m.group(2)).upper()))
                if m.group(1) == "SH" and not self.title and i <= 4:
                    pass
        for idx, (ln, name) in enumerate(heads):
            end = heads[idx + 1][0] - 1 if idx + 1 < len(heads) else n
            self.sections.setdefault(name, (ln + 1, end))
        for i, l in enumerate(lines, 1):
            if l.startswith(".Dd "):
                self.date = unescape(l[4:]).strip()
            elif l.startswith(".TH ") and not self.date:
                mquote = re.findall(r'"([^"]*)"', l)
                date = ""
                for q in mquote:
                    if re.search(r"\d{4}", q):
                        date = q
                        break
                if not date:
                    parts = l[4:].split()
                    date = parts[2] if len(parts) >= 3 else ""
                self.date = unescape(date).strip()
            elif l.startswith(".Dt ") and not self.title:
                self.title = l[4:].split()[0] if len(l[4:].split()) > 0 else ""
        self._scan_blocks()

    def section(self, name: str) -> tuple[int, int] | None:
        name = name.upper()
        if name in self.sections:
            return self.sections[name]
        for k, v in self.sections.items():
            if k.startswith(name):
                return v
        return None

    def section_text(self, name: str, limit_lines: int | None = None) -> tuple[str, list[int]]:
        sec = self.section(name)
        if not sec:
            return "", []
        a, b = sec
        if limit_lines:
            b = min(b, a + limit_lines)
        return self.render(a, b)

    # -- block scan --------------------------------------------------------
    @staticmethod
    def _ip_tag_text(rest: str) -> str:
        """Tag text of a `.IP <tag> [indent]` line: quoted tag, or the text minus a trailing indent."""
        s = rest.strip()
        if s.startswith('"'):
            m = re.match(r'^"((?:[^"\\]|\\.)*)"', s)
            if m:
                s = m.group(1)
        else:
            m = re.match(r"^(.*?)\s+(\d+)\s*$", s)
            if m:
                s = m.group(1)
        return re.sub(r"\s+", " ", unescape(s)).strip()

    def _scan_blocks(self):
        lines = self.lines
        n = len(lines)
        i = 1
        cur_sec = ""
        while i <= n:
            l = lines[i - 1]
            m = SECTION_MACRO.match(l)
            if m:
                cur_sec = clean_macro_arg(m.group(2)).upper()
                i += 1
                continue
            if l.startswith(".It ") or l == ".It":
                tag = l[3:].strip() if len(l) > 3 else ""
                tag_start = i
                j = i + 1
                if tag.startswith("Xo"):
                    # header continues until .Xc
                    hdr = []
                    while j <= n and not lines[j - 1].startswith(".Xc"):
                        hdr.append(lines[j - 1])
                        j += 1
                    tag = " ".join(h[1:] if h.startswith(".") else h for h in hdr)
                    tag_end = j
                    j += 1
                else:
                    tag_end = i
                body_start = j
                body_end = self._block_end(j, stop_on_it=True)
                self.blocks.append({"kind": "it", "tag_raw": tag, "tag_start": tag_start,
                                    "tag_end": tag_end, "body_start": body_start,
                                    "body_end": body_end, "section": cur_sec})
                i = body_end + 1 if body_end >= body_start else j
                continue
            if l in (".TP", ".TP 1", ".TP 2") or l.startswith(".TP ") or l == ".TQ" or l.startswith(".TQ "):
                j = i + 1
                # skip leading blank lines
                while j <= n and lines[j - 1].strip() == "":
                    j += 1
                tag_lines = []
                tag_start = j
                while j <= n and len(tag_lines) < 3:
                    raw = lines[j - 1]
                    if raw.strip() == "":
                        break
                    tag_lines.append(raw)
                    # a tag continues when it ends with a comma, is a bare macro, or the next line
                    # is another tag macro (.BR/.B/...) continuing the same header
                    nxt = lines[j] if j < n else ""
                    nxt_tm = bool(TAG_MACRO.match(nxt))
                    if raw.rstrip().endswith(",") or raw.strip() in (".B", ".I", ".BR", ".BI") \
                            or (nxt_tm and raw.lstrip().startswith(".")):
                        j += 1
                        continue
                    break
                tag_end = tag_start + len(tag_lines) - 1
                body_start = tag_end + 1
                body_end = self._block_end(body_start, stop_on_it=False)
                tag_raw = " ".join(tag_lines)
                self.blocks.append({"kind": "tp", "tag_raw": tag_raw, "tag_start": tag_start,
                                    "tag_end": tag_end, "body_start": body_start,
                                    "body_end": body_end, "section": cur_sec})
                i = body_end + 1 if body_end >= body_start else body_start
                continue
            # .HP (help2man): the tag is the plain line(s) after .HP, the body follows the .IP
            if l.strip() == ".HP" or l.startswith(".HP "):
                j = i + 1
                while j <= n and lines[j - 1].strip() == "":
                    j += 1
                tag_lines = []
                tag_start = j
                while j <= n and len(tag_lines) < 4:
                    raw = lines[j - 1]
                    if raw.strip() == "" or raw.lstrip().startswith("."):
                        break
                    tag_lines.append(raw)
                    j += 1
                    if not raw.rstrip().endswith(","):
                        break
                if not tag_lines:
                    i += 1
                    continue
                tag_end = tag_start + len(tag_lines) - 1
                body_start = tag_end + 1
                while body_start <= n and lines[body_start - 1].strip() in (".IP", ".IP 0", ".IP 2", ".IP 4", ".IP 8"):
                    body_start += 1
                body_end = self._block_end(body_start, stop_on_it=False)
                self.blocks.append({"kind": "hp", "tag_raw": " ".join(tag_lines), "tag_start": tag_start,
                                    "tag_end": tag_end, "body_start": body_start,
                                    "body_end": body_end, "section": cur_sec})
                i = body_end + 1 if body_end >= body_start else body_start
                continue
            # .IP <tag> [indent] (pod2man, POSIX man pages): tag starts with '-' only
            if l == ".IP" or l.startswith(".IP ") or l.startswith(".IP\t"):
                rest = l[3:].strip()
                tag = self._ip_tag_text(rest) if rest else ""
                if tag.startswith("-") and len(tag) <= 100:
                    body_start = i + 1
                    body_end = self._block_end(body_start, stop_on_it=False)
                    self.blocks.append({"kind": "ip", "tag_raw": rest, "tag_start": i, "tag_end": i,
                                        "body_start": body_start, "body_end": body_end,
                                        "section": cur_sec})
                    i = body_end + 1 if body_end >= body_start else body_start
                    continue
                i += 1
                continue
            # asciidoctor (util-linux): an unmarked tag line starting with an option, body in .RS/.RE
            if not l.startswith(".") and i < n and lines[i].lstrip().startswith(".RS"):
                rm = re.sub(r"\s+", " ", unescape(l)).strip()
                if rm.startswith("-") and len(rm) <= 120:
                    body_start = i + 1
                    depth = 0
                    k = body_start
                    while k <= n:
                        s2 = lines[k - 1].strip()
                        if s2.startswith(".RS"):
                            depth += 1
                        elif s2.startswith(".RE"):
                            depth -= 1
                            if depth <= 0:
                                break
                        k += 1
                    body_end = min(k, n)
                    self.blocks.append({"kind": "pt", "tag_raw": l, "tag_start": i, "tag_end": i,
                                        "body_start": body_start, "body_end": body_end,
                                        "section": cur_sec})
                    i = body_end + 1
                    continue
            i += 1

    def _block_end(self, j: int, stop_on_it: bool) -> int:
        """Body runs until the next block start / section head / .Pp separation."""
        lines = self.lines
        n = len(lines)
        k = j
        while k <= n:
            s = lines[k - 1]
            if SECTION_MACRO.match(s) or s.startswith(".TP") or s.startswith(".TQ") or \
                    s.startswith(".HP") or s.startswith(".IP ") or s == ".IP":
                break
            if s.startswith(".PD") or s.startswith(".IX") or s.startswith(".IX "):
                break
            if stop_on_it and (s.startswith(".It ") or s == ".It" or s == ".El"):
                break
            if not stop_on_it and s in (".El", ".Pp", ".PP") and k > j:
                break
            if s.startswith(".RS") or s.startswith(".RE"):
                k += 1
                continue
            k += 1
        end = k - 1
        while end > j and lines[end - 1].strip() == "":
            end -= 1
        return end

    # -- rendering ---------------------------------------------------------
    def render(self, a: int, b: int, nl: bool = False) -> tuple[str, list[int]]:
        """Render source lines [a, b] to plain text and a per-char source-line map."""
        chars: list[tuple[str, int]] = []
        glue = False
        for ln in range(a, min(b, len(self.lines)) + 1):
            raw = self.lines[ln - 1]
            rendered = ""
            if raw.startswith('.\\"') or raw.startswith(".\\#"):
                continue
            if raw.startswith("."):
                body = raw[1:]
                parts = body.split()
                if not parts:
                    continue
                mac, args = parts[0], parts[1:]
                if mac in ("Pp", "sp", "br", "nf", "fi", "LP", "PP", "P", "HP", "TP", "IP"):
                    chars.append(("\n", ln))
                    glue = False
                    continue
                if mac in ("Dd", "Dt", "Os", "TH", "Sh", "SH", "Ss", "SS", "Bl", "El", "Bk", "Ek",
                           "Sm", "Xo", "Xc", "Bd", "Ed", "RS", "RE", "TS", "TE", "T&", "It", "TQ",
                           "PD", "IX",
                           "so", "nr", "ds", "if", "ie", "el", "UR", "UE", "MT", "ME", "EX",
                           "EE", "PD", "in", "ti", "ll", "ad", "hy", "na", "nh", "de"):
                    continue
                if mac == "Nm":
                    rendered = unescape(args[0]) if args else (self.nm or "")
                elif mac in ("BR", "BI", "RB", "RI", "IR", "IB"):
                    rendered = "".join(unescape(a2) for a2 in args).replace('"', "")
                elif mac in ("B", "I", "SM", "SB", "R"):
                    rendered = " ".join(unescape(a2) for a2 in args)
                elif mac == "Xr":
                    rendered = render_mdoc(["Xr"] + args, self.nm)
                elif mac in ("Fl", "Ar", "Op", "Sq", "Dq", "Ql", "Cm", "Li", "Va", "Pa", "Ev",
                             "Em", "Sy", "No", "Ic", "Dv", "Er", "Mt", "An", "Ft", "Vt", "Fn"):
                    rendered = render_mdoc([mac] + args, self.nm)
                elif mac == "Ns":
                    glue = True
                    continue
                else:
                    rendered = " ".join(unescape(a2) for a2 in args)
            else:
                rendered = unescape(raw)
            rendered = re.sub(r"\s+", " ", rendered).strip()
            if not rendered:
                continue
            if chars and not glue and chars[-1][0] not in ("\n", " "):
                chars.append((" ", ln))
            for ch in rendered:
                chars.append((ch, ln))
            glue = False
        # collapse
        out_chars: list[str] = []
        out_lines: list[int] = []
        prev_space = False
        # next non-space character after each index (precomputed: the forward scan over
        # chars[idx+1:] made render() quadratic and hung on multi-megabyte pages, 2-R45)
        nxt_non = [""] * len(chars)
        carry = ""
        for i in range(len(chars) - 1, -1, -1):
            nxt_non[i] = carry
            if chars[i][0] not in (" ", "\n"):
                carry = chars[i][0]
        for idx, (ch, ln) in enumerate(chars):
            if ch == "\n":
                if out_chars and out_chars[-1] != "\n":
                    out_chars.append("\n")
                    out_lines.append(ln)
                prev_space = False
                continue
            if ch == " ":
                if prev_space or not out_chars or out_chars[-1] == "\n":
                    continue
                if nxt_non[idx] in ".,;:)":
                    continue
                prev_space = True
            else:
                prev_space = False
            out_chars.append(ch)
            out_lines.append(ln)
        text = "".join(out_chars).strip()
        if not text:
            return "", []
        lead = len("".join(out_chars)) - len("".join(out_chars).lstrip())
        unit = out_chars if not nl else out_chars
        # map: strip helper applied on join; simplest correct approach: rebuild from stripped start
        # find first non-space index in out_chars
        k0 = 0
        while k0 < len(out_chars) and out_chars[k0] == " ":
            k0 += 1
        lmap = out_lines[k0:k0 + len(text)]
        if nl:
            text = text.replace("\n", "\n")
        return text, lmap

    # -- named extractions --------------------------------------------------
    def name_line(self) -> tuple[str, list[int]]:
        """The NAME one-liner: mdoc .Nd, otherwise the first NAME body line."""
        sec = self.section("NAME")
        if not sec:
            return "", []
        a, b = sec
        for ln in range(a, b + 1):
            l = self.lines[ln - 1]
            m = re.match(r"^\.Nd\s+(.*)$", l)
            if m:
                return unescape(m.group(1)).strip(), [ln]
        text, lmap = self.render(a, b)
        # drop the leading "name - " / "name, name2 - " program list
        t = text
        if " - " in t:
            t = t.split(" - ", 1)[1].strip()
        else:
            t = t.split(" \u2014 ", 1)[-1].strip()
        return t, lmap

    def synopsis(self) -> tuple[str, list[int]]:
        text, lmap = self.render(*self.section("SYNOPSIS")) if self.section("SYNOPSIS") else ("", [])
        return text, lmap

    def see_also(self) -> list[dict]:
        sec = self.section("SEE ALSO")
        if not sec:
            return []
        a, b = sec
        out: list[dict] = []
        seen = set()
        for ln in range(a, b + 1):
            l = self.lines[ln - 1]
            for m in re.finditer(r"\.Xr\s+(\S+)\s+(\d\w*)", l):
                key = (m.group(1), m.group(2))
                if key not in seen:
                    seen.add(key)
                    out.append({"name": m.group(1), "section": m.group(2), "line": ln})
        text, lmap = self.render(a, b)
        for m in re.finditer(r"([A-Za-z0-9_.+<>-]+)\((\d[A-Za-z]{0,3})\)", text):
            name, secn = m.group(1), m.group(2)
            key = (name, secn)
            if key in seen:
                continue
            seen.add(key)
            # approximate line: first line whose rendered text contains the token
            ln = lmap[min(m.start(), len(lmap) - 1)] if lmap else a
            out.append({"name": name, "section": secn, "line": ln})
        return out

    def block_tag(self, b: dict) -> str:
        """Rendered tag text of a scanned block of any kind (`.It`, `.IP`, `.TP`), one line."""
        if b["kind"] == "it":
            tag = render_mdoc(b["tag_raw"].split(), self.nm)
        elif b["kind"] == "ip":
            tag = self._ip_tag_text(b["tag_raw"])
        else:
            tag = render_tag_line(b["tag_raw"], self.nm)
        return re.sub(r"\s+", " ", tag).strip()

    def option_blocks(self) -> list[dict]:
        """Blocks whose rendered tag starts with an option form.

        pod2man / POSIX pages put the short and long form of ONE option in two consecutive
        `.IP` blocks (`.IP \\-a 4` / `.PD 0` / `.IP \\--addresses 4` / `.PD` / body): a block with
        no body whose successor is separated only by `.IX`/`.PD` markers is merged into one option.
        """
        out = []
        for b in self.blocks:
            if b["kind"] == "it":
                tag = render_mdoc(b["tag_raw"].split(), self.nm)
            elif b["kind"] == "ip":
                tag = self._ip_tag_text(b["tag_raw"])
            else:
                tag = render_tag_line(b["tag_raw"], self.nm)
            tag = re.sub(r"\s+", " ", tag).strip()
            if not tag or not tag.startswith("-"):
                continue
            out.append(dict(b, tag_text=tag))
        merged = []
        i = 0
        while i < len(out):
            b = out[i]
            if b["body_end"] < b["body_start"] and i + 1 < len(out):
                nx = out[i + 1]
                gap = self.lines[b["tag_end"]:nx["tag_start"] - 1] if nx["tag_start"] > b["tag_end"] else []
                if all((g.strip() == "" or g.startswith(".IX") or g.startswith(".PD")) for g in gap):
                    m = dict(b)
                    m["tag_text"] = b["tag_text"].rstrip(",") + ", " + nx["tag_text"]
                    m["tag_end"] = nx["tag_end"]
                    m["body_start"] = nx["body_start"]
                    m["body_end"] = nx["body_end"]
                    merged.append(m)
                    i += 2
                    continue
            merged.append(b)
            i += 1
        return merged

    def inline_option_forms(self) -> list[dict]:
        """Options that occur as inline `Fl` macros (SYNOPSIS `.Op Fl x` or DESCRIPTION prose).

        2-R28: 63 % of macOS option tokens sit inline in DESCRIPTION, not in an OPTIONS list, so
        a page can document its whole option set without a single `.It Fl` block (e.g. dmesg,
        awk).  A candidate form is accepted only when the same name occurs as a `Fl` argument on
        that line (the macro is the document's own claim); the description is the rendered line
        minus the option header, if any prose remains.
        """
        out = []
        for secname in ("SYNOPSIS", "DESCRIPTION"):
            sec = self.section(secname)
            if not sec:
                continue
            a, b = sec
            for ln in range(a, b + 1):
                raw = self.lines[ln - 1]
                if raw.startswith(".It ") or raw.startswith(".It"):
                    continue
                toks = raw[1:].split() if raw.startswith(".") else raw.split()
                if "Fl" not in toks:
                    continue
                names = set()
                j = 0
                while j < len(toks):
                    if toks[j] == "Fl":
                        if j + 1 < len(toks) and toks[j + 1] == "Fl" and j + 2 < len(toks):
                            names.add(toks[j + 2].strip(".,;:)"))
                            j += 3
                            continue
                        if j + 1 < len(toks):
                            names.add(toks[j + 1].strip(".,;:)"))
                            j += 2
                            continue
                    j += 1
                names = {n for n in names if n and n != "Fl" and re.match(r"^[A-Za-z0-9][-\w]*$", n)}
                if not names:
                    continue
                rendered, _ = self.render(ln, ln)
                m = re.search(r"(?<![\w-])--?[A-Za-z0-9][-\w]*", rendered)
                if not m:
                    continue
                header = rendered[m.start():m.start() + 48]
                text = rendered
                out.append({"line": ln, "rendered": rendered, "names": names, "header": header,
                            "section": secname})
        return out


def clean_macro_arg(s: str) -> str:
    return unescape(s).strip().strip('"')
