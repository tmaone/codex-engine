#!/usr/bin/env python3
"""cards/missing_surface.py — programs known to rely on environment variables or configuration
files whose card documents none (2-R41 §5).

The `known_dependency` column is EXTERNAL knowledge (man pages of the upstream project, info
pages, program behaviour) — it is not in the snapshot's documents and is not a card claim.  The
`doc_reason` column is measured from the snapshot: does the card have a man page, does that page
carry an ENVIRONMENT / FILES section.

Writes docs/2-research/data/program-surface/OPS-missing.json.
Usage: python3 cards/missing_surface.py [--root data/cards] [--programs data/programs]
"""
from __future__ import annotations

import argparse
import glob
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(HERE)
OUT = os.path.join(REPO, "docs", "2-research", "data", "program-surface", "OPS-missing.json")

# (program, known dependency — external, doc reason category)
MISSING = [
    ("path_helper", "/etc/paths, /etc/paths.d/* (builds PATH from the file list)",
     "man page has no FILES or ENVIRONMENT section"),
    ("cp", "POSIXLY_CORRECT, VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX (--backup)",
     "GNU coreutils man page has no ENVIRONMENT or FILES section"),
    ("mv", "POSIXLY_CORRECT, VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX (--backup)",
     "GNU coreutils man page has no ENVIRONMENT or FILES section"),
    ("ln", "VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX (--backup)",
     "GNU coreutils man page has no ENVIRONMENT or FILES section"),
    ("install", "VERSION_CONTROL, SIMPLE_BACKUP_SUFFIX, POSIXLY_CORRECT",
     "GNU coreutils man page has no ENVIRONMENT or FILES section"),
    ("ls", "LS_COLORS, TIME_STYLE, QUOTING_STYLE, BLOCK_SIZE (macOS ls documents them; GNU does not)",
     "GNU coreutils man page has no ENVIRONMENT section; macOS ls has one (11 vars there)"),
    ("date", "TZ (GNU date man page has no ENVIRONMENT section; macOS date documents TZ)",
     "GNU man page has no ENVIRONMENT section"),
    ("sort", "TMPDIR, LC_COLLATE/LC_CTYPE/LC_ALL/LC_NUMERIC/LANG (macOS sort documents 10; GNU does not)",
     "GNU man page has no ENVIRONMENT section"),
    ("sed", "POSIXLY_CORRECT, TMPDIR",
     "GNU man page has no ENVIRONMENT or FILES section"),
    ("xargs", "POSIXLY_CORRECT",
     "GNU man page has no ENVIRONMENT or FILES section"),
    ("tar", "TZ, locale variables, VERSION_CONTROL/SIMPLE_BACKUP_SUFFIX (macOS bsdtar documents 5: TAPE, TZ, LANG, TAR_*_OPTIONS)",
     "GNU tar man page has no ENVIRONMENT section; FILES absent"),
    ("mktemp", "TMPDIR",
     "GNU man page has no ENVIRONMENT section (debian/ubuntu get TMPDIR from the info/help text only)"),
    ("crontab", "VISUAL, EDITOR, SHELL, TZ; /etc/crontab, /var/spool/cron",
     "man page documents no ENVIRONMENT section; macOS has FILES only (2 paths)"),
    ("at", "VISUAL, EDITOR, SHELL, LOGNAME, TZ",
     "man page has no ENVIRONMENT section (macOS at has FILES only: 6 paths)"),
    ("perl", "PERL5LIB, PERL5OPT, PERL5DB, PERLLIB",
     "ENVIRONMENT section exists but only says 'See ENVIRONMENT in perlrun' — 0 entries extractable"),
    ("ssh", "15 variables and 29 paths on macOS/debian/gentoo/opensuse (SSH_AUTH_SOCK, ~/.ssh/config, ...)",
     "nixos family: no man page in the snapshot (card documents 0; the same program has 15/29 elsewhere)"),
    ("sudo", "18-19 variables and /private/etc/sudo.conf on macOS/nixos (EDITOR, SUDO_*, ...)",
     "fedora family: no man page in the snapshot (card documents 0; the same program has 18/1 elsewhere)"),
    ("git", "GIT_DIR, GIT_AUTHOR_NAME, GIT_COMMITTER_*, HOME, XDG_CONFIG_HOME, ~/.gitconfig",
     "nixos family: no man page in the snapshot"),
    ("defaults", "~/Library/Preferences/*.plist, /Library/Preferences (NSGlobalDomain)",
     "man page has no FILES or ENVIRONMENT section"),
    ("scp", "SSH_AUTH_SOCK, ~/.ssh/config, /etc/ssh/ssh_config (scp runs ssh)",
     "man page has no ENVIRONMENT or FILES section (it defers to ssh(1) by reference)"),
]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--root", default=os.path.join(REPO, "data", "cards"))
    ap.add_argument("--programs", default=os.path.join(REPO, "data", "programs"))
    a = ap.parse_args()
    sys.path.insert(0, os.path.join(REPO, "probes", "graph"))
    import roff  # noqa: E402

    facts = {}
    for snap in sorted(os.listdir(a.root)):
        sd = os.path.join(a.root, snap)
        if not os.path.isdir(sd) or snap.startswith("_"):
            continue
        fam = snap.split("-arm64-")[0]
        for name in os.listdir(sd):
            p = os.path.join(sd, name, "card.json")
            if os.path.isfile(p):
                c = json.load(open(p, encoding="utf-8"))
                facts.setdefault(name, {})[fam] = (
                    len(c["env_vars"]["value"]), len(c["config_files"]["value"]),
                    bool(c["coverage"]["value"]["man"]["present"]), snap)

    def sections(snap, name):
        d = os.path.join(a.programs, snap, "programs", name, "man")
        if not os.path.isdir(d):
            return []
        files = sorted([os.path.join(r, f) for r, _, fs in os.walk(d) for f in fs],
                       key=lambda x: (0 if "/man1/" in x else 1, len(x)))
        for f in files:
            t = roff.read_text(f)
            if not t.strip() or t.lstrip().startswith(".so "):
                continue
            pg = roff.ManPage(t, nm=name, path=f)
            keys = []
            for k in pg.sections:
                ku = k.split('\\"')[0].strip().upper()
                if ku.startswith(("ENVIRONMENT", "FILE")):
                    keys.append(ku)
            return sorted(set(keys))
        return []

    out = []
    for name, dep, reason in MISSING:
        f = facts.get(name) or {}
        if not f:
            continue
        empty = sorted(k for k, v in f.items() if v[0] == 0 and v[1] == 0)
        with_data = sorted(k for k, v in f.items() if v[0] or v[1])
        # section facts from one family that has a man page
        secs = {}
        for fam, v in sorted(f.items()):
            if v[2]:
                secs[fam] = sections(v[3], name)
        out.append({"program": name, "known_dependency": dep, "doc_reason": reason,
                    "families_with_card": sorted(f), "families_empty": empty,
                    "families_with_data": with_data,
                    "max_env_vars": max(v[0] for v in f.values()),
                    "max_config_files": max(v[1] for v in f.values()),
                    "man_sections_env_or_files": secs})
    payload = {"generated_by": "cards/missing_surface.py",
               "note": "known_dependency is external knowledge (upstream docs/behaviour), not a card claim; "
                       "the doc_reason and section facts are measured from the snapshot",
               "count": len(out), "programs": out}
    with open(OUT, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, ensure_ascii=False, indent=1)
    print(f"wrote {OUT}: {len(out)} programs")
    for r in out:
        print(f"  {r['program']:14s} empty_in={len(r['families_empty'])}/{len(r['families_with_card'])} "
              f"max={r['max_env_vars']}env/{r['max_config_files']}cfg  secs={r['man_sections_env_or_files']}")


if __name__ == "__main__":
    main()
