"""R-PROG-4 probe — man-page structure census, mandoc -T tree parse attempt, lint, rendering.

Read-only over /usr/share/man. Writes PROG-r4-manstructure.json.
"""
import collections, json, os, random, re, subprocess, time

MAN = "/usr/share/man"
secs = sorted(d for d in os.listdir(MAN) if os.path.isdir(os.path.join(MAN, d)))
pages = []
for s in secs:
    for f in sorted(os.listdir(os.path.join(MAN, s))):
        if f.endswith((".gz", ".bz2", ".xz")):
            continue
        pages.append(os.path.join(MAN, s, f))

HEAD = re.compile(r"^\.(Dd|TH)\b")
def read(p):
    with open(p, "rb") as fh:
        return fh.read()

c = collections.Counter()
headings = collections.Counter()
heads_per_page = collections.Counter()
macro_pages = collections.Counter()
macro_total = collections.Counter()
nonascii_pages = 0
so_pages = 0
tables_pages = 0
opts_missing = []
heading_sets = collections.Counter()
MAX = 9

WANT = ["NAME", "SYNOPSIS", "DESCRIPTION", "OPTIONS", "ENVIRONMENT", "FILES",
        "EXIT STATUS", "EXAMPLES", "SEE ALSO", "AUTHORS", "BUGS", "STANDARDS", "HISTORY",
        "COMMANDS", "DIAGNOSTICS", "SECURITY CONSIDERATIONS", "NOTES", "ERRORS"]
MACROS = [".Fl", ".Ar", ".Op", ".Pa", ".Ev", ".Bl", ".It", ".Xr", ".Nm", ".Cm", ".Dv", ".Va", ".Fd"]

for p in pages:
    b = read(p)
    try:
        t = b.decode("utf-8", "replace")
    except Exception:
        t = b.decode("latin-1", "replace")
    lines = t.split("\n")
    c["pages"] += 1
    if b"\x80" <= b[-200:] <= b"\xff" or any(x > 127 for x in b[:4000]):
        nonascii_pages += 1
    is_mdoc = False
    is_man = False
    for ln in lines[:40]:
        if ln.startswith(".Dd"):
            is_mdoc = True
        if ln.startswith(".TH"):
            is_man = True
    if is_mdoc and not is_man:
        c["mdoc_only"] += 1
    elif is_man and not is_mdoc:
        c["man_only"] += 1
    elif is_mdoc and is_man:
        c["both_headers"] += 1
    else:
        c["no_prologue"] += 1
    if "\n.so " in t[:200]:
        so_pages += 1
    present = set()
    for ln in lines:
        m = re.match(r'^\.(Sh|SH)\s+"?([^"\\]+)"?', ln)
        if m:
            h = re.sub(r"\s+", " ", m.group(2)).strip().upper()
            headings[h] += 1
            if len(present) < MAX:
                present.add(h)
        for mac in MACROS:
            if ln.startswith(mac) and (len(ln) == len(mac) or ln[len(mac)] in " \t"):
                macro_total[mac] += 1
                macro_pages[mac] += 1
        if ln.startswith(".TS"):
            tables_pages += 1
    for w in WANT:
        if w in present:
            heading_sets[w] += 1
    if "OPTIONS" not in present:
        opts_missing.append(os.path.basename(p))

c2 = dict(c)
c2["nonascii_pages"] = nonascii_pages
c2["so_pages"] = so_pages
c2["table_pages"] = tables_pages
c2["section_dirs"] = secs
c2["per_section"] = {s: len(os.listdir(os.path.join(MAN, s))) for s in secs}

# ---------- line-level census for the "OPTIONS" block shape (man(7) .TP vs mdoc .It) ----------
tp_pages = 0
it_pages = 0
for p in pages:
    t = read(p).decode("utf-8", "replace")
    if re.search(r"^\.TP\b", t, re.M):
        tp_pages += 1
    if re.search(r"^\.It\b", t, re.M):
        it_pages += 1

partA = {
    "counts": c2,
    "headings_top": dict(headings.most_common(25)),
    "heading_presence_pages": {w: heading_sets.get(w, 0) for w in WANT},
    "heading_presence_pct": {w: round(100.0 * heading_sets.get(w, 0) / c["pages"], 1) for w in WANT},
    "macro_total": dict(macro_total.most_common()),
    "macro_pages": dict(macro_pages.most_common()),
    "pages_with_TP_list": tp_pages,
    "pages_with_It_list": it_pages,
}

# ---------- Part B: mandoc -T tree parse of the OPTIONS section (mdoc) ----------
NODE = re.compile(r"^(\s*)(\S+) \((\w+)\)(.*)$")
TEXT = re.compile(r'^(\s*)(.*) \((text|comment)\)(.*)$')


def tree_parse(path):
    p = subprocess.run(["mandoc", "-T", "tree", path], capture_output=True, timeout=20)
    out = p.stdout.decode("utf-8", "replace")
    if not out.strip():
        return {"error": "no tree", "stderr": p.stderr.decode()[:200]}
    rows = []
    for ln in out.split("\n")[7:]:
        if not ln.strip():
            continue
        m = TEXT.match(ln)
        if m:
            rows.append((len(m.group(1)), m.group(2), "text", m.group(3), m.group(4)))
            continue
        m = NODE.match(ln)
        if m:
            rows.append((len(m.group(1)), m.group(2), m.group(3), m.group(4), ""))
    # section slice: the Sh block whose head text is OPTIONS (or the man(7) SH)
    secs_out, i = [], 0
    while i < len(rows):
        ind, tok, typ, rest, _ = rows[i]
        if tok == "Sh" and typ == "block":
            base = ind
            j = i + 1
            head_text = []
            while j < len(rows) and not (rows[j][0] == base and rows[j][2] == "block" and j > i + 1):
                if rows[j][0] > base:
                    break
                j += 1
            # head text is in the following head node
            k = i + 1
            while k < len(rows) and rows[k][0] > base and rows[k][2] != "body":
                if rows[k][2] == "text":
                    head_text.append(rows[k][1])
                k += 1
            name = " ".join(head_text).strip().upper()
            end = k
            while end < len(rows) and not (rows[end][0] <= base and end > i and rows[end][2] in ("block", "head") and rows[end][0] == base):
                end += 1
            secs_out.append((name, (i, end)))
            i = end
        else:
            i += 1

    def flatten(nodes):
        out = []
        for (ind, tok, typ, rest, _r) in nodes:
            if typ == "text":
                out.append(tok)
            elif tok == "Fl":
                out.append("-")
            elif tok in ("Op",):
                out.append("[")
            elif tok in ("Ar", "Pa", "Ev", "Cm", "Va"):
                pass
            elif tok == "Xr":
                out.append("(see)")
        return "".join(out)

    result = {"sections": [n for n, _ in secs_out], "options": None}
    for name, (a, b) in secs_out:
        if name != "OPTIONS":
            continue
        block = rows[a:b]
        base = block[0][0]
        items = []
        idx = 0
        while idx < len(block):
            ind, tok, typ, rest, _r = block[idx]
            if tok == "It" and typ == "block":
                j = idx + 1
                sub = []
                while j < len(block) and block[j][0] > ind:
                    sub.append(block[j])
                    j += 1
                # split the item's head from its body: head is the first child block
                head = [n for n in sub if n[2] == "text" or n[1] in ("Fl", "Ar", "Op", "Cm", "Brq", "Ao", "Ns")]
                txt = []
                for (i2, t2, ty2, r2, _x) in sub:
                    if ty2 == "text":
                        txt.append(t2)
                    elif t2 == "Fl":
                        txt.append("-")
                    elif t2 == "Xr":
                        txt.append("see-also")
                label = "".join(txt)
                items.append(label[:80])
                idx = j
            else:
                idx += 1
        result["options"] = items
    return result


random.seed(11)
cands = [p for p in pages if os.path.basename(p).endswith(".1") or "man1" in p]
sample = random.sample(cands, min(12, len(cands)))
partB = []
for p in sample:
    r = tree_parse(p)
    r["page"] = os.path.basename(p)
    r["bytes"] = os.path.getsize(p)
    partB.append(r)

# ---------- Part C: mandoc -T lint over 200 pages ----------
lint_types = collections.Counter()
lint_pages_with = 0
lint_examples = []
for p in pages[:400]:
    pr = subprocess.run(["mandoc", "-T", "lint", p], capture_output=True, timeout=15)
    txt = (pr.stdout + pr.stderr).decode("utf-8", "replace")
    msgs = [l for l in txt.split("\n") if l.strip()]
    if any("outdated mandoc.db" in l for l in msgs):
        msgs = [l for l in msgs if "outdated mandoc.db" not in l]
    if msgs:
        lint_pages_with += 1
        for l in msgs:
            m = re.search(r":\s*(ERROR|WARNING|STYLE|UNSUPP|BADARG)[^:]*:\s*(.*)", l)
            key = (m.group(1), m.group(2)[:60]) if m else ("?", l[:60])
            lint_types[key] += 1
            if len(lint_examples) < 12:
                lint_examples.append(l[:160])

partC = {"pages_checked": len(pages[:400]), "pages_with_messages": lint_pages_with,
         "top": [{"type": k[0], "msg": k[1], "n": n} for k, n in lint_types.most_common(15)],
         "examples": lint_examples}

# ---------- Part D: rendering comparison ----------
rend = []
for p in sample[:8]:
    name = os.path.basename(p)
    local = "/usr/share/man/man1/" + name
    if not os.path.exists(local):
        continue
    pr = subprocess.run(["man", "-P", "cat", name[:-2]], capture_output=True, timeout=20)
    raw = pr.stdout
    pr2 = subprocess.run("man -P cat %s | col -b" % name[:-2], shell=True, capture_output=True, timeout=20)
    colb = pr2.stdout
    pr3 = subprocess.run(["mandoc", "-T", "utf8", local], capture_output=True, timeout=20)
    mdoc = pr3.stdout
    rend.append({"page": name, "man_bytes": len(raw), "man_backspaces": raw.count(b"\x08"),
                 "col_b_bytes": len(colb), "col_b_backspaces": colb.count(b"\x08"),
                 "mandoc_utf8_bytes": len(mdoc), "mandoc_backspaces": mdoc.count(b"\x08"),
                 "man_nonascii": sum(1 for x in raw[:4000] if x > 127),
                 "mandoc_nonascii": sum(1 for x in mdoc[:4000] if x > 127)})

# ---------- Part E: man path resolution ----------
env = dict(os.environ)
env.pop("MANPATH", None)
res = {}
for cmd in ["man -w tar", "man -w git", "man -w printf", "man -M /usr/share/man -w tar",
            "man -S 1 -w tar", "man -w -s 1 tar", "MANPATH=/usr/share/man man -w tar",
            "man -w 1 printf", "man -w ls"]:
    pr = subprocess.run(cmd, shell=True, capture_output=True, text=True, env=env, timeout=20)
    res[cmd] = {"rc": pr.returncode, "out": (pr.stdout.strip() or pr.stderr.strip())[:160]}

out = {"ts": time.strftime("%Y-%m-%dT%H:%M:%S"), "host": "macOS 27.3.1 arm64",
       "partA_structure_census": partA, "partB_tree_parse_sample": partB,
       "partC_lint": partC, "partD_rendering": rend, "partE_man_resolution": res}
dest = os.path.join(os.path.dirname(os.path.abspath(__file__)), "PROG-r4-manstructure.json")
with open(dest, "w") as fh:
    json.dump(out, fh, indent=1)
print(json.dumps(partA["counts"], indent=1))
print("headings:", json.dumps(partA["heading_presence_pct"], indent=1))
print("macros:", json.dumps(partA["macro_total"], indent=1))
print("TPpages", tp_pages, "Itpages", it_pages)
print("partB:", json.dumps([{k: v for k, v in r.items() if k in ("page", "sections", "options")} for r in partB], indent=1)[:2500])
print("partC:", json.dumps(partC["top"][:8], indent=1))
print("partD:", json.dumps(rend[:3], indent=1))
print("partE:", json.dumps({k: v["out"] for k, v in res.items()}, indent=1))
