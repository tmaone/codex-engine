"""R-PROG-3 probe — re-score the pilot's 120-program help-form sample with text-aware rules.

The pilot kept only (rc, length, vocab) and a lenient rule; this re-run keeps stdout/stderr text so
that four candidate detection rules can be compared and false positives named. Same sample, same
10 forms, same 1.5 s timeout, LC_ALL=C, stdin closed. Writes PROG-r3-helpform-classifier.json.
"""
import json, os, re, random, subprocess, time

DIRS = ["/bin", "/usr/bin", "/sbin", "/usr/sbin"]
safe_re = re.compile(r"^(shutdown|reboot|halt|kill|killall|pkill|rm|mv|cp|dd|ln|chmod|chown|sudo|su|passwd|"
                     r"dscl|launchctl|diskutil|newfs|hdiutil|sysadminctl|spctl|csrutil|nvram|pmset|"
                     r"softwareupdate|tmutil|fdesetup|security|login|logout|mount|umount|rcp|rsh|ssh|scp)$")
bins = {}
for d in DIRS:
    for e in sorted(os.listdir(d)):
        p = os.path.join(d, e)
        if os.path.isfile(p) and os.access(p, os.X_OK):
            bins.setdefault(e, d)
random.seed(7)
cands = sorted(b for b in bins if bins[b] == "/usr/bin" and not safe_re.match(b))
sample = random.sample(cands, min(120, len(cands)))
FORMS = ["--help", "-h", "-help", "-?", "--usage", "-H", "help", "h", "?", "usage"]
VOCAB = re.compile(r"\b(usage|options|synopsis|flags|commands|arguments)\b", re.I)
USAGE_LINE = re.compile(r"^\s*usage\b|^\s*\S+\s+usage\b|usage:\s", re.I)
DASH_LINE = re.compile(r"^\s*-{1,2}[A-Za-z0-9?\[]")
LISTING = re.compile(r"^\s*(total\s+\d+|\d+\s+\S+|[d-][rwx-]{9})")
env = dict(os.environ, LC_ALL="C", LANG="C")

recs, t0 = [], time.time()
for b in sample:
    r = {"name": b, "forms": {}}
    for f in FORMS:
        try:
            p = subprocess.run([os.path.join(bins[b], b), f], capture_output=True, timeout=1.5,
                               stdin=subprocess.DEVNULL, env=env)
            out = p.stdout.decode("utf-8", "replace")
            err = p.stderr.decode("utf-8", "replace")
            ok = (p.stderr or p.stdout)
            r["forms"][f] = {"rc": p.returncode, "out_len": len(out), "err_len": len(err),
                             "out_vocab": bool(VOCAB.search(out)), "err_vocab": bool(VOCAB.search(err)),
                             "out_usage": bool(USAGE_LINE.search(out)),
                             "out_dash_lines": sum(1 for l in out.split("\n") if DASH_LINE.match(l)),
                             "out_listing_lines": sum(1 for l in out.split("\n") if LISTING.match(l)),
                             "out1": out.split("\n", 1)[0][:90], "err1": err.split("\n", 1)[0][:90]}
        except subprocess.TimeoutExpired:
            r["forms"][f] = {"timeout": True, "rc": None, "out_len": 0, "err_len": 0}
        except OSError as e:
            r["forms"][f] = {"oserror": str(e)[:80], "rc": None, "out_len": 0, "err_len": 0}
    recs.append(r)


def c_pilot(v):
    """Pilot rule: stream>80 chars and (vocab or rc==0)."""
    if v.get("timeout"):
        return False
    n = v.get("out_len", 0) + v.get("err_len", 0)
    return n > 80 and (v.get("out_vocab") or v.get("err_vocab") or v.get("rc") == 0)


def c_stdout_vocab(v):
    """Strict: help only when stdout carries the usage vocabulary."""
    if v.get("timeout"):
        return False
    return v.get("out_len", 0) > 40 and v.get("out_vocab")


def c_shape(v):
    """Structural: stdout usage vocabulary plus >=2 option lines, not a directory listing."""
    if v.get("timeout"):
        return False
    return (v.get("out_len", 0) > 40 and v.get("out_vocab") and v.get("out_dash_lines", 0) >= 2
            and v.get("out_listing_lines", 0) < 2)


def c_stderr_error_help(v):
    """Error-shaped help: nothing on stdout, usage vocabulary on stderr, non-zero exit."""
    if v.get("timeout"):
        return False
    return (v.get("out_len", 0) == 0 and v.get("err_len", 0) > 80 and v.get("err_vocab")
            and v.get("rc") not in (0, None))


RULES = {"R1_pilot_lenient": c_pilot, "R2_stdout_vocab": c_stdout_vocab,
         "R3_shape": c_shape, "R4_stderr_error_help": c_stderr_error_help}

summary = {}
for rname, fn in RULES.items():
    per_form = {f: sum(1 for r in recs if fn(r["forms"][f])) for f in FORMS}
    union = sum(1 for r in recs if any(fn(r["forms"][f]) for f in FORMS))
    summary[rname] = {"per_form": per_form, "union": union}

# disagreements: pilot says help, shape rule says no
fp = []
for r in recs:
    for f in FORMS:
        v = r["forms"][f]
        if c_pilot(v) and not c_shape(v):
            fp.append({"name": r["name"], "form": f, "rc": v.get("rc"), "out_len": v.get("out_len"),
                       "out1": v.get("out1"), "out_vocab": v.get("out_vocab"),
                       "out_listing_lines": v.get("out_listing_lines")})
# programs the shape rule rescues that --help/-h miss
rescued = []
for r in recs:
    if not (c_shape(r["forms"]["--help"]) or c_shape(r["forms"]["-h"])):
        for f in FORMS[2:]:
            if c_shape(r["forms"][f]):
                rescued.append({"name": r["name"], "form": f, "out1": r["forms"][f].get("out1"), "rc": r["forms"][f].get("rc")})
rescue_names = sorted({x["name"] for x in rescued})

out = {"ts": time.strftime("%Y-%m-%dT%H:%M:%S"), "n": len(recs), "sample": sample,
       "records": recs,
       "summary": summary, "lenient_false_positives": fp[:60],
       "lenient_fp_count": len(fp), "rescued_by_extended_form": rescued, "rescue_names": rescue_names,
       "elapsed_s": round(time.time() - t0, 1)}
dest = os.path.join(os.path.dirname(os.path.abspath(__file__)), "PROG-r3-helpform-classifier.json")
with open(dest, "w") as fh:
    json.dump(out, fh, indent=1)
print(json.dumps({k: v["union"] for k, v in summary.items()}))
for k, v in summary.items():
    print(k, v["per_form"])
print("lenient FP:", len(fp), fp[:8])
print("rescued names:", rescue_names, "events:", len(rescued), rescued[:6])
