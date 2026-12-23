#!/usr/bin/env python3
"""R-PROG-6 probes (read-only, macOS 27.3.1 host): programs that are TUIs,
daemons or interactive tools, and what their documentation form is.

For each name: run `<name> --help` and `<name> -h` with stdin=/dev/null, 2 s
timeout, LC_ALL=C; record exit code, stdout length, stderr length, and whether
the text contains "usage"/"options" vocabulary. Nothing that reads stdin is
left running (timeout kills it).

Writes PROG-r6-probes.json.
"""
import json, os, subprocess

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "PROG-r6-probes.json")
NAMES = [
    # TUI / pager / editor
    "top", "less", "more", "vi", "man", "most", "nano", "ed", "pico", "tmux", "screen", "watch",
    # daemons (system)
    "sshd", "cupsd", "syslogd", "mDNSResponder", "ntpd", "launchd", "configd",
    # interactive / line-oriented tools
    "sftp", "ftp", "telnet", "bc", "mail", "sqlite3", "python3", "lua", "psql",
    # multi-role / filters (should have help; the control group)
    "grep", "sed", "awk", "sort", "tee", "xargs", "env", "timeout", "nice",
    # multi-call style on this host
    "shasum", "md5", "openssl", "zip", "unzip", "tar", "gzip",
]

ENV = {"PATH": "/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin", "LC_ALL": "C",
       "HOME": os.environ.get("HOME", "/Users/mds")}


def probe(name, flag):
    try:
        p = subprocess.run([name, flag], capture_output=True, text=True, timeout=2,
                           stdin=subprocess.DEVNULL, env=ENV)
    except FileNotFoundError:
        return None
    except subprocess.TimeoutExpired:
        return {"rc": None, "timeout": True, "out": 0, "err": 0, "vocab": False}
    txt = (p.stdout + p.stderr)
    low = txt.lower()
    return {"rc": p.returncode, "timeout": False, "out": len(p.stdout), "err": len(p.stderr),
            "vocab": ("usage" in low) or ("options" in low), "chars": len(txt)}


def which(name):
    for d in ENV["PATH"].split(":"):
        if os.access(os.path.join(d, name), os.X_OK):
            return os.path.join(d, name)
    return None

res = {}
for n in NAMES:
    path = which(n)
    if not path:
        res[n] = {"present": False}
        continue
    res[n] = {"present": True, "path": path,
              "--help": probe(n, "--help"), "-h": probe(n, "-h")}

# multi-call / applet surfaces visible on this host
multi = {}
for n, cmd in {"openssl": "openssl list -commands", "shasum": None}.items():
    multi[n] = which(n)

json.dump({"date": "2026-12-23", "host": "macOS 27.3.1 arm64", "probe": res, "multi": multi},
          open(OUT, "w"), indent=1)

summary = {k: (("present" if v["present"] else "absent") if v["present"] else "absent") for k, v in res.items()}
nohelp = [k for k, v in res.items() if v["present"] and not ((v["--help"] or {}).get("chars", 0) > 80 or (v["-h"] or {}).get("chars", 0) > 80)]
print(json.dumps({"present": sum(1 for v in res.values() if v["present"]),
                  "no_help_over_80_chars": nohelp}, indent=1))
