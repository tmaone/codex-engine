"""Pilot census of the macOS (darwin arm64) program surface: counts, man coverage, --help coverage.
Read-only; runs `--help` on a safe sample with a 2 s timeout and stdin closed.
"""
import os, subprocess, json, random, re

DIRS = ["/bin", "/usr/bin", "/sbin", "/usr/sbin"]
MAN = "/usr/share/man"
out = {"dirs": {}, "man": {}, "help_sample": {}}

bins = {}
for d in DIRS:
    names = []
    for e in sorted(os.listdir(d)):
        p = os.path.join(d, e)
        try:
            st = os.stat(p)  # follows symlink
        except OSError:
            continue
        if os.path.isfile(p) and os.access(p, os.X_OK):
            names.append(e)
            bins.setdefault(e, []).append(d)
    out["dirs"][d] = {"entries": len(os.listdir(d)), "executables": len(names)}

out["unique_basenames"] = len(bins)

# man pages
mans = {}
for sec in os.listdir(MAN):
    if not sec.startswith("man"):
        continue
    p = os.path.join(MAN, sec)
    if not os.path.isdir(p):
        continue
    n = 0
    for f in os.listdir(p):
        n += 1
        base = f.split(".")[0]
        mans.setdefault(base, set()).add(sec)
    out["man"][sec] = n

out["man_unique_names"] = len(mans)
out["bins_with_man"] = sum(1 for b in bins if b in mans)
out["bins_with_man_pct"] = round(100.0 * out["bins_with_man"] / len(bins), 1)

# help sample
random.seed(7)
safe_re = re.compile(r"^(shutdown|reboot|halt|kill|killall|pkill|rm|mv|cp|dd|ln|chmod|chown|sudo|su|passwd|"
                     r"dscl|launchctl|diskutil|newfs|hdiutil|sysadminctl|spctl|csrutil|nvram|pmset|"
                     r"softwareupdate|tmutil|fdesetup|security|login|logout|mount|umount|rcp|rsh|ssh|scp)$")
cands = sorted(b for b in bins if "/usr/bin" in bins[b] and not safe_re.match(b))
sample = random.sample(cands, min(120, len(cands)))
env = dict(os.environ, LC_ALL="C", LANG="C")
res = []
for b in sample:
    rec = {"name": b}
    for flag in ("--help", "-h"):
        try:
            p = subprocess.run([os.path.join(bins[b][0], b), flag], capture_output=True,
                               timeout=2, stdin=subprocess.DEVNULL, env=env)
            txt = (p.stdout + p.stderr).decode("utf-8", "replace")
            rec[flag] = {"rc": p.returncode, "len": len(txt),
                         "usage": bool(re.search(r"usage", txt, re.I))}
        except subprocess.TimeoutExpired:
            rec[flag] = {"timeout": True}
        except OSError as e:
            rec[flag] = {"oserror": str(e)}
        if rec[flag].get("len", 0) > 80:
            break
    res.append(rec)

n = len(res)
h = sum(1 for r in res if r.get("--help", {}).get("len", 0) > 80 or r.get("-h", {}).get("len", 0) > 80)
usage = sum(1 for r in res if (r.get("--help", {}).get("usage") or r.get("-h", {}).get("usage")))
out["help_sample"] = {"n": n, "any_help_gt80": h, "usage_word": usage,
                      "median_len": sorted([max(r.get("--help", {}).get("len", 0), r.get("-h", {}).get("len", 0)) for r in res])[n // 2],
                      "no_help": [r["name"] for r in res if not (r.get("--help", {}).get("len", 0) > 80 or r.get("-h", {}).get("len", 0) > 80)]}
out["help_sample_records"] = res
print(json.dumps(out, indent=1))
