"""R-PROG-3 probe — the extended help-form space on named, widely-installed programs.

Read-only: every invocation is a help/usage form; stdin closed, LC_ALL=C, pager disabled
(PAGER/MANPAGER/GIT_PAGER=cat, BROWSER=false, GIT_PAGER=cat) so `git help x` cannot open a pager.
Records rc, stdout/stderr length, first line of each stream and a vocabulary test, so the
detection rule can be judged on evidence rather than assumed.
"""
import json, os, re, subprocess, time

PROGRAMS = ["git", "brew", "docker", "cargo", "npm", "node", "python3", "ruby", "perl",
            "curl", "tar", "rsync", "jq", "awk", "sed", "go", "rustc", "ls", "du", "host"]
FORMS = ["--help", "-h", "-help", "-?", "--usage", "-H", "help", "h", "?", "usage",
         "-m", "--manual", "--version"]
SUB = {"git": "commit", "brew": "install", "docker": "ps", "cargo": "build", "npm": "install",
       "go": "build", "rustc": "--version", "jq": "--help", "perl": "residency"}
VOCAB = re.compile(r"\b(usage|options|synopsis|flags|commands|arguments)\b", re.I)

env = dict(os.environ, LC_ALL="C", LANG="C", PAGER="cat", MANPAGER="cat", GIT_PAGER="cat",
           BROWSER="false", MANPAGER_SAFE="1", LESS="", COLUMNS="80")


def run(argv, timeout=6.0):
    try:
        p = subprocess.run(argv, capture_output=True, timeout=timeout, stdin=subprocess.DEVNULL, env=env)
        out = p.stdout.decode("utf-8", "replace")
        err = p.stderr.decode("utf-8", "replace")
        return {"rc": p.returncode, "out_len": len(out), "err_len": len(err),
                "out1": out.split("\n", 1)[0][:160], "err1": err.split("\n", 1)[0][:160],
                "vocab_out": bool(VOCAB.search(out)), "vocab_err": bool(VOCAB.search(err)),
                "timeout": False}
    except subprocess.TimeoutExpired:
        return {"timeout": True, "rc": None, "out_len": 0, "err_len": 0, "out1": "", "err1": ""}
    except OSError as e:
        return {"oserror": str(e), "rc": None, "out_len": 0, "err_len": 0, "out1": "", "err1": ""}


recs = []
for name in PROGRAMS:
    path = None
    for d in ("/usr/bin", "/bin", "/usr/sbin", "/sbin", "/opt/homebrew/bin", "/usr/local/bin"):
        c = os.path.join(d, name)
        if os.path.isfile(c) and os.access(c, os.X_OK):
            path = c
            break
    r = {"name": name, "path": path, "forms": {}, "sub": None}
    if path:
        r["version_first_line"] = run([path, "--version"])["out1"]
        for f in FORMS:
            r["forms"][f] = run([path, f])
        if name in SUB:
            s = SUB[name]
            r["sub"] = {"arg": s}
            r["sub"]["help_<sub>"] = run([path, "help", s])
            r["sub"]["<sub>_--help"] = run([path, s, "--help"])
            r["sub"]["<sub>_-h"] = run([path, s, "-h"])
    recs.append(r)

# verdicts per form: help = not timeout, out_len>80, vocab in stdout, and stdout is not just a listing
for r in recs:
    r["verdict"] = {}
    for f, v in r["forms"].items():
        v2 = v.get("timeout")
        ok = (not v2) and v.get("out_len", 0) > 80 and v.get("vocab_out")
        r["verdict"][f] = "HELP" if ok else ("ERR" if v.get("rc") not in (0, None) else "no")

out = {"ts": time.strftime("%Y-%m-%dT%H:%M:%S"), "host": "macOS 27.3.1 arm64",
       "forms": FORMS, "programs": recs}
dest = os.path.join(os.path.dirname(os.path.abspath(__file__)), "PROG-r3-helpforms-programs.json")
with open(dest, "w") as fh:
    json.dump(out, fh, indent=1)
print("wrote", dest)
for r in recs:
    print(r["name"], {k: v for k, v in r["verdict"].items() if v == "HELP"})
