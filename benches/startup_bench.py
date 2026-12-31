#!/usr/bin/env python3
"""Cold-start bench (Annex I: <= 80 ms for `codex get` on macOS and Linux).

Runs a command N times through a clean process each time and prints median / p95 / min / max in
milliseconds. Usage:

    python3 benches/startup_bench.py [--bin target/release/codex] [--runs 20]

Environment:
    ISOLATED=1  measure with a fresh temporary HOME / CODEX_CONFIG_HOME / CODEX_STATE_DIR
                (first-run shape) instead of the caller's environment.
"""

import argparse
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

# `codex get 'fs.cwd'` as named in the order is not a cell in this build (the fs domain root
# resolves at `fs`, the environment at `env.<NAME>`); the closest single-cell reads are measured
# alongside the requested shape and the error path.
COMMANDS = [
    ("get fs.cwd", ["get", "fs.cwd"]),
    ("get fs", ["get", "fs"]),
    ("get env.PATH", ["get", "env.PATH"]),
    ("get env.PATH --json", ["get", "env.PATH", "--json"]),
    ("--version", ["--version"]),
    ("--help", ["--help"]),
]


def p95(values):
    ordered = sorted(values)
    index = min(len(ordered) - 1, max(0, round(0.95 * (len(ordered) - 1))))
    return ordered[index]


def env_for(isolated, home):
    env = {
        "PATH": os.environ.get("PATH", "/usr/bin:/bin"),
        "HOME": home,
        "TERM": "dumb",
        "LC_ALL": "C",
    }
    if isolated:
        env["XDG_CONFIG_HOME"] = os.path.join(home, ".config")
        env["CODEX_CONFIG_HOME"] = os.path.join(home, ".config", "codex")
        env["CODEX_STATE_DIR"] = os.path.join(home, "state")
    else:
        for key in ("XDG_CONFIG_HOME", "CODEX_CONFIG_HOME", "CODEX_STATE_DIR", "XDG_CACHE_HOME"):
            if key in os.environ:
                env[key] = os.environ[key]
    return env


def bench(binary, args, runs, env):
    times = []
    for _ in range(runs):
        started = time.perf_counter()
        result = subprocess.run(
            [binary, *args],
            env=env,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        elapsed_ms = (time.perf_counter() - started) * 1000.0
        times.append(elapsed_ms)
    return times


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", default="target/release/codex")
    parser.add_argument("--runs", type=int, default=20)
    parser.add_argument("--isolated", action="store_true", default=os.environ.get("ISOLATED") == "1")
    parser.add_argument("--label", default="")
    ns = parser.parse_args()

    binary = os.path.abspath(ns.bin)
    if not os.path.exists(binary):
        raise SystemExit("binary not found: %s" % binary)

    temp_home = None
    if ns.isolated:
        temp_home = tempfile.mkdtemp(prefix="codex-bench-home-")
        home = temp_home
    else:
        home = os.environ.get("HOME", "/tmp")
    env = env_for(ns.isolated, home)

    print("binary: %s" % binary)
    print("host:   %s" % (" ".join(os.uname())))
    print("runs:   %d per command · isolated=%s%s" % (ns.runs, ns.isolated, (" · " + ns.label) if ns.label else ""))
    print("")
    print("%-20s %8s %8s %8s %8s" % ("command", "median", "p95", "min", "max"))
    worst_median = 0.0
    for label, args in COMMANDS:
        warm = bench(binary, args, 2, env)  # page-cache warm-up, not counted
        times = bench(binary, args, ns.runs, env)
        median = statistics.median(times)
        if label in ("get fs", "get env.PATH"):
            worst_median = max(worst_median, median)
        print(
            "%-20s %7.1f ms %7.1f ms %7.1f ms %7.1f ms"
            % (label, median, p95(times), min(times), max(times))
        )
        del warm
    if temp_home:
        shutil.rmtree(temp_home, ignore_errors=True)
    print("")
    print("budget: `codex get` median <= 80 ms -> %s (worst single-cell get median %.1f ms)" % (
        "PASS" if worst_median <= 80.0 else "FAIL", worst_median))
    return 0


if __name__ == "__main__":
    sys.exit(main())
