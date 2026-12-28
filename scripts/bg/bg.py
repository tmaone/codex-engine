#!/usr/bin/env python3
"""Background task manager for codex-engine long-running jobs (project rule: §4.7 of PLAN-two-sprints.md).

Usage:
  python3 scripts/bg/bg.py list
  python3 scripts/bg/bg.py status [NAME]
  python3 scripts/bg/bg.py start NAME      # detached (new session), no-op if alive or complete
  python3 scripts/bg/bg.py ensure NAME     # start if not alive and not complete
  python3 scripts/bg/bg.py stop NAME

Registry: scripts/bg/tasks.json (one entry per background job; every job must be registered).
PID files: data/bg/<name>.pid
"""
import json, os, signal, subprocess, sys, time

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REG = os.path.join(REPO, "scripts", "bg", "tasks.json")
PIDDIR = os.path.join(REPO, "data", "bg")


def load_reg():
    with open(REG) as f:
        return json.load(f)["tasks"]


def pidfile(name):
    return os.path.join(PIDDIR, name + ".pid")


def read_pid(name):
    try:
        return int(open(pidfile(name)).read().strip())
    except Exception:
        return None


def alive(pid):
    if not pid:
        return False
    try:
        os.kill(pid, 0)
        return True
    except OSError:
        return False


def progress(name, t):
    """Done / total from the task's own state, if declared."""
    out = {}
    sp = t.get("state_path")
    if sp:
        p = os.path.join(REPO, sp)
        if os.path.exists(p):
            try:
                s = json.load(open(p))
                c = s.get("counts") or {}
                out["done"] = c.get("done") or (len(s.get("done") or []) if isinstance(s.get("done"), list) else None)
                out["counts"] = c
            except Exception as e:  # pragma: no cover
                out["state_error"] = str(e)
    rp = t.get("records_path")
    if rp:
        p = os.path.join(REPO, rp)
        if os.path.exists(p):
            n = sum(1 for _ in open(p))
            out["records"] = n
            out["records_lines"] = n
    total = t.get("total")
    if total:
        out["total"] = total
        d = out.get("records") or out.get("done")
        if d:
            out["remaining"] = max(0, total - d)
    lp = t.get("log")
    if lp:
        p = os.path.join(REPO, lp)
        if os.path.exists(p):
            try:
                lines = open(p, errors="replace").read().strip().splitlines()
                out["last_log"] = lines[-1][:200] if lines else ""
            except Exception:
                pass
    return out


def cmd_list(args):
    reg = load_reg()
    for name, t in reg.items():
        pid = read_pid(name)
        print(f"{name}: alive={alive(pid)} pid={pid} round={t.get('round')} :: {t.get('description','')[:80]}")
    return 0


def cmd_status(args):
    reg = load_reg()
    names = [args.name] if args.name else list(reg)
    for name in names:
        t = reg[name]
        pid = read_pid(name)
        st = {"name": name, "round": t.get("round"), "cmd": t.get("command"), "pid": pid,
              "alive": alive(pid), "resumable": t.get("resumable"), "est": t.get("est")}
        st.update(progress(name, t))
        print(json.dumps(st, indent=1))
    return 0


def _complete(name, t):
    """A task is complete when its records reached the declared total."""
    p = progress(name, t)
    return bool(t.get("total") and p.get("records") is not None and p["records"] >= t["total"])


def cmd_start(args):
    reg = load_reg()
    name = args.name
    t = reg[name]
    os.makedirs(PIDDIR, exist_ok=True)
    pid = read_pid(name)
    if alive(pid):
        print(f"{name}: already running pid {pid}")
        return 0
    if _complete(name, t):
        print(f"{name}: complete ({t.get('total')} records) — not starting")
        return 0
    cwd = os.path.join(REPO, t.get("cwd", "."))
    log = os.path.join(REPO, t["log"])
    os.makedirs(os.path.dirname(log), exist_ok=True)
    lf = open(log, "a")
    # start_new_session => new session & process group: survives the parent's death (Hermes restart)
    p = subprocess.Popen(t["command"], shell=True, cwd=cwd, stdout=lf, stderr=subprocess.STDOUT,
                         stdin=subprocess.DEVNULL, start_new_session=True)
    open(pidfile(name), "w").write(str(p.pid))
    print(f"{name}: started pid {p.pid} (session detached)")
    return 0


def cmd_ensure(args):
    reg = load_reg()
    name = args.name
    t = reg[name]
    pid = read_pid(name)
    if alive(pid):
        print(f"{name}: alive pid {pid}")
        return 0
    if _complete(name, t):
        print(f"{name}: complete — nothing to do")
        return 0
    return cmd_start(args)


def cmd_stop(args):
    reg = load_reg()
    name = args.name
    pid = read_pid(name)
    if not alive(pid):
        print(f"{name}: not running")
        return 0
    os.kill(pid, signal.SIGTERM)
    print(f"{name}: SIGTERM sent to {pid} (also kill the task's server process if any)")
    return 0


def main():
    ap = __import__("argparse").ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    sub.add_parser("list")
    s = sub.add_parser("status"); s.add_argument("name", nargs="?")
    s = sub.add_parser("start"); s.add_argument("name")
    s = sub.add_parser("ensure"); s.add_argument("name")
    s = sub.add_parser("stop"); s.add_argument("name")
    a = ap.parse_args()
    return {"list": cmd_list, "status": cmd_status, "start": cmd_start, "ensure": cmd_ensure, "stop": cmd_stop}[a.cmd](a)


if __name__ == "__main__":
    sys.exit(main())
