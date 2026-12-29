"""Pilot 2 — the help-form space on macOS 27.3.1 (arm64).
Same 120-name sample as the first pilot; probes 10 candidate help invocations per program with a
1.5 s timeout, stdin closed, LC_ALL=C. A form 'yields help' when stdout+stderr > 80 chars and
(contains a usage/option vocabulary OR exit code 0).
"""
import os, subprocess, json, random, re, time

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
VOCAB = re.compile(r"usage|options|synopsis|flags|commands", re.I)
env = dict(os.environ, LC_ALL="C", LANG="C")

recs, t0 = [], time.time()
for b in sample:
    r = {"name": b, "forms": {}}
    for f in FORMS:
        try:
            p = subprocess.run([os.path.join(bins[b], b), f], capture_output=True, timeout=1.5,
                               stdin=subprocess.DEVNULL, env=env)
            txt = (p.stdout + p.stderr).decode("utf-8", "replace")
            r["forms"][f] = {"rc": p.returncode, "len": len(txt),
                             "help": bool(len(txt) > 80 and (VOCAB.search(txt) or p.returncode == 0))}
        except subprocess.TimeoutExpired:
            r["forms"][f] = {"timeout": True, "help": False}
        except OSError as e:
            r["forms"][f] = {"oserror": str(e), "help": False}
    recs.append(r)

def has(r, forms):
    return any(r["forms"].get(f, {}).get("help") for f in forms)

classic = ["--help", "-h"]
union_all = FORMS
extra = [f for f in FORMS if f not in classic]
summary = {
    "n": len(recs),
    "classic_help": sum(has(r, classic) for r in recs),
    "all_forms_help": sum(has(r, union_all) for r in recs),
    "gained_by_extended_forms": [r["name"] for r in recs if has(r, union_all) and not has(r, classic)],
    "no_form_help": [r["name"] for r in recs if not has(r, union_all)],
    "per_form": {f: sum(1 for r in recs if r["forms"][f].get("help")) for f in FORMS},
    "per_form_timeout": {f: sum(1 for r in recs if r["forms"][f].get("timeout")) for f in FORMS},
    "elapsed_s": round(time.time() - t0, 1),
}
print(json.dumps({"summary": summary, "records": recs}, indent=1))
