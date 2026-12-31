#!/usr/bin/env python3
"""Regenerate the roster table in models/models.md from `codex models list --json`.

Usage: python3 models/roster_table.py   (prints the markdown table on stdout)
"""
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
binary = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/debug/codex"


def main() -> int:
    home = tempfile.mkdtemp()
    env = dict(os.environ, HOME=home, CODEX_STATE_DIR=home + "/state",
               CODEX_CONFIG_HOME=home + "/.config/codex", PATH="/usr/bin:/bin")
    out = subprocess.run([str(binary), "models", "list", "--json"], capture_output=True, text=True, env=env, check=True).stdout
    data = json.loads(out)
    print(f"<!-- generated from `codex models list --json` (roster {data['roster_version']}); source: {data['source']} -->")
    print()
    print("| id | state | class | variants | gates | host fit (MB) | licence | evidence |")
    print("|---|---|---|---|---|---|---|---|")
    for m in data["models"]:
        gates = "; ".join(f"{g['class']}: {g['result']}" for g in m["gates"])
        fit = m["fit"].get("ram_this_host_mb", "")
        print(f"| `{m['id']}` | {m['state']} | {', '.join(m['classes'])} | {', '.join(m['variants'])} | {gates} | {fit} | {m['licence']} | {m['evidence']} |")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
