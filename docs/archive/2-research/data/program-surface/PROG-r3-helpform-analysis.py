"""R-PROG-3 — second-pass analysis of PROG-r3-helpform-classifier.json.

Turns the per-(program, form) features into the classification the report uses:
  full_help   stdout carries the usage vocabulary and an option list (or >300 chars)
  usage_error stderr carries the vocabulary, stdout is empty (the BSD `usage:` error)
  silent      rc 0 and no output
  other_work  rc 0 with substantive non-help stdout (e.g. `ls -h` listing, `du -h` sizes)
Writes PROG-r3-helpform-analysis.json.
"""
import json, os

HERE = os.path.dirname(os.path.abspath(__file__))
d = json.load(open(os.path.join(HERE, "PROG-r3-helpform-classifier.json")))
recs = d["records"]
FORMS = ["--help", "-h", "-help", "-?", "--usage", "-H", "help", "h", "?", "usage"]


def classify(v):
    if v.get("timeout"):
        return "timeout"
    if v.get("oserror"):
        return "oserror"
    out_v, err_v = v.get("out_vocab"), v.get("err_vocab")
    ol, el, rc = v.get("out_len", 0), v.get("err_len", 0), v.get("rc")
    if out_v and ol > 40 and (v.get("out_dash_lines", 0) >= 2 or ol > 300):
        return "full_help"
    if (not out_v) and err_v and el > 300:
        return "full_help_stderr"
    if (not out_v) and err_v and el > 40:
        return "usage_error"
    if rc == 0 and ol == 0 and el == 0:
        return "silent"
    if rc == 0 and ol > 0:
        return "other_work"
    if ol == 0 and el == 0:
        return "silent"
    return "other"


cls = {}
for r in recs:
    cls[r["name"]] = {f: classify(r["forms"][f]) for f in FORMS}

per_form = {f: {"full_help": 0, "usage_error": 0} for f in FORMS}
for n, fs in cls.items():
    for f in FORMS:
        c = fs[f]
        if c in ("full_help", "usage_error"):
            per_form[f][c] += 1

union_full = [n for n in cls if any(cls[n][f] in ("full_help","full_help_stderr") for f in FORMS)]
union_any = [n for n in cls if any(cls[n][f] in ("full_help", "usage_error") for f in FORMS)]
classic_full = [n for n in cls if cls[n]["--help"] == "full_help" or cls[n]["-h"] == "full_help"]
classic_any = [n for n in cls if cls[n]["--help"] in ("full_help", "usage_error") or cls[n]["-h"] in ("full_help", "usage_error")]
rescue_full = sorted(set(union_full) - set(classic_full))
rescue_any = sorted(set(union_any) - set(classic_any))
no_help = sorted(set(cls) - set(union_any))

# forms whose only effect is an error, and the aliasing cases (a flag that changes behaviour)
aliased = []
for r in recs:
    v = r["forms"]["-h"]
    c = cls[r["name"]]["-h"]
    if c in ("other_work", "other") and v.get("out_len", 0) > 60:
        aliased.append({"name": r["name"], "form": "-h", "class": c, "out1": v.get("out1"),
                        "out_listing_lines": v.get("out_listing_lines")})
    v = r["forms"]["-H"]
    c = cls[r["name"]]["-H"]
    if c in ("other_work", "other") and v.get("out_len", 0) > 60:
        aliased.append({"name": r["name"], "form": "-H", "class": c, "out1": v.get("out1"),
                        "out_listing_lines": v.get("out_listing_lines")})

out = {"n": len(recs), "per_form": per_form,
       "union_full_help": len(union_full), "union_full_or_usage": len(union_any),
       "classic_full_help": len(classic_full), "classic_any": len(classic_any),
       "rescued_by_extended_full_help": rescue_full, "rescued_by_extended_any": rescue_any,
       "no_help_at_all": no_help, "aliased_flags": aliased[:40],
       "class_counts": {c: sum(1 for n in cls for f in FORMS if cls[n][f] == c)
                        for c in ("full_help", "usage_error", "other_work", "silent", "other", "timeout")}}
with open(os.path.join(HERE, "PROG-r3-helpform-analysis.json"), "w") as fh:
    json.dump(out, fh, indent=1)
print(json.dumps({k: v for k, v in out.items() if k not in ("per_form", "aliased_flags")}, indent=1)[:2200])
print("per_form", json.dumps(per_form))
print("aliased", json.dumps(aliased[:10], indent=1))
