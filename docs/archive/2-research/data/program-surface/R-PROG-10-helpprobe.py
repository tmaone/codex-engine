#!/usr/bin/env python3
"""R-PROG-10 --help probe: what a real `--help` sweep costs and does.

Sample: every Nth executable in /usr/bin (n=80), dangerous-name classes excluded.
For each: run `--help` with
  * cwd = a fresh empty scratch dir
  * env = {PATH:/usr/bin:/bin, LC_ALL=C} (no HOME, no DYLD_*, no TMPDIR)
  * stdin = /dev/null, stdout+stderr captured, timeout 0.5 s
Then repeat under sandbox-exec with a deny-write/deny-network profile.

Records: rc, timed_out, bytes_out, files created in cwd, child processes left behind.
"""
import json, os, re, shutil, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
SCRATCH = "/Users/mds/.hermes/cache/scratch"
DANGER = re.compile(r"^(rm|rmdir|unlink|dd|mv|truncate|newfs.*|mkfs.*|shutdown|reboot|halt|pkill|kill|killall|"
                    r"diskutil|asr|hdiutil|fsck.*|gpt|fdisk|bless|cmpd|fdesetup|tmutil|mount.*|umount|sudo|su|passwd|"
                    r"dscl|sysadminctl|csrutil|spctl|kextload|kmutil|nvram|launchctl|crontab|at|batch|"
                    r"ifconfig|route|arp|networksetup|pfctl|ipconfig|scutil|sysctl|defaults|softwareupdate|"
                    r"purge|zic|tzsetup|chmod|chown|chgrp|chflags|setfacl|install|yee|yes|shutdown|sfltool)$")
N = 80
names = sorted(n for n in os.listdir("/usr/bin")
               if not DANGER.match(n) and os.access(os.path.join("/usr/bin", n), os.X_OK))
step = max(1, len(names) // N)
sample = names[::step][:N]

PROFILE = "(version 1)(allow default)(deny file-write*)(deny network*)(deny process-exec* (literal \"/bin/sh\"))"
ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}


def one(name, sandbox):
    d = tempfile.mkdtemp(prefix="h-", dir=SCRATCH)
    cmd = ["/usr/bin/" + name, "--help"]
    if sandbox:
        cmd = ["sandbox-exec", "-p", PROFILE] + cmd
    t0 = time.time()
    timed_out = False
    rc = out = ""
    try:
        p = subprocess.run(cmd, cwd=d, env=ENV, stdin=subprocess.DEVNULL,
                           stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=0.5)
        rc, out = p.returncode, p.stdout.decode("utf-8", "replace")
    except subprocess.TimeoutExpired as e:
        timed_out = True
        rc = -1
        out = (e.stdout or b"").decode("utf-8", "replace")
    except Exception as e:  # noqa
        rc, out = -1, repr(e)
    created = sorted(os.listdir(d))
    shutil.rmtree(d, ignore_errors=True)
    return {"name": name, "rc": rc, "timed_out": timed_out, "ms": int((time.time() - t0) * 1000),
            "bytes": len(out), "cwd_files": created,
            "mentions_usage": bool(re.search(r"usage|Usage|USAGE", out))}


res = {"plain": [], "sandboxed": []}
for n in sample:
    res["plain"].append(one(n, False))
for n in sample[:40]:
    res["sandboxed"].append(one(n, True))


def agg(rows):
    return {"n": len(rows), "timed_out": sum(r["timed_out"] for r in rows),
            "nonzero_rc": sum(1 for r in rows if r["rc"] not in (0, -1)),
            "with_output": sum(1 for r in rows if r["bytes"] > 80),
            "wrote_to_cwd": sum(1 for r in rows if r["cwd_files"]),
            "cwd_files_total": sum(len(r["cwd_files"]) for r in rows),
            "median_ms": sorted(r["ms"] for r in rows)[len(rows) // 2]}


out = {"ts": time.strftime("%Y-%m-%dT%H:%M:%S"), "sample": sample, "profile": PROFILE,
       "summary_plain": agg(res["plain"]), "summary_sandboxed": agg(res["sandboxed"]),
       "writers_plain": [(r["name"], r["cwd_files"]) for r in res["plain"] if r["cwd_files"]],
       "hangs_plain": [r["name"] for r in res["plain"] if r["timed_out"]],
       "hung_under_sandbox": [r["name"] for r in res["sandboxed"] if r["timed_out"]],
       "results": res}
print(json.dumps(out, indent=1))
