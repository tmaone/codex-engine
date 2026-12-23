#!/usr/bin/env python3
"""R-PROG-1/2 host probe (v2): attribution signals over the WHOLE standard surface.

Read-only. For every non-directory entry in /bin /usr/bin /sbin /usr/sbin records
  - lipo -archs (all)
  - codesign -dv: Identifier, Platform identifier, CodeDirectory flags (adhoc?),
    TeamIdentifier, Authority lines (all; macOS 27 platform binaries show none)
  - pkgutil --file-info: owning receipt, if any (all)
  - otool -l LC_BUILD_VERSION minos/sdk (sample every 11th)
  - stat: mode, nlink, size, mtime, birthtime
Writes PROG-r2-macos-provenance-probe.json in this directory.
"""
import collections
import json
import os
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__))
STD = ["/bin", "/usr/bin", "/sbin", "/usr/sbin"]


def run(cmd, timeout=10):
    try:
        r = subprocess.run(cmd, shell=True, capture_output=True, text=True, timeout=timeout)
        return (r.stdout + r.stderr).strip()
    except Exception as e:  # noqa
        return f"ERR {e}"


def surface():
    out = []
    for d in STD:
        try:
            names = sorted(os.listdir(d))
        except OSError:
            continue
        for n in names:
            p = os.path.join(d, n)
            if os.path.isdir(p) and not os.path.islink(p):
                continue
            out.append(p)
    return out


paths = surface()
arch_dist = collections.Counter()
ident = collections.Counter()
sig_dist = collections.Counter()
pkg_dist = collections.Counter()
team_dist = collections.Counter()
platform_dist = collections.Counter()
authority_dist = collections.Counter()
nlink_dist = collections.Counter()
inode_groups = collections.Counter()
rows = []
minos_dist = collections.Counter()

for i, p in enumerate(paths):
    try:
        st = os.stat(p)
    except OSError:
        continue
    lipo = run(f"lipo -archs {json.dumps(p)} 2>/dev/null", timeout=6)
    arch_dist[lipo or "not-macho"] += 1
    cs = run(f"codesign -dv {json.dumps(p)} 2>&1 | head -14")
    m_id = re.search(r"^Identifier=(.*)$", cs, re.M)
    m_plat = re.search(r"^Platform identifier=(\S+)", cs, re.M)
    m_flags = re.search(r"CodeDirectory v=\d+ size=\d+ flags=(0x[0-9a-f]+\([^)]*\))", cs)
    m_team = re.search(r"^TeamIdentifier=(\S+)", cs, re.M)
    auths = re.findall(r"^Authority=(.*)$", cs, re.M)
    if "not signed" in cs or "no signature" in cs.lower():
        sig = "unsigned"
    elif m_flags and "adhoc" in m_flags.group(1):
        sig = "adhoc"
    elif m_plat:
        sig = "platform-embedded"
    elif auths:
        sig = "authority-signed"
    elif m_flags:
        sig = "embedded-no-authority"
    else:
        sig = "unknown"
    sig_dist[sig] += 1
    ident[m_id.group(1) if m_id else "(none)"] += 1
    platform_dist[m_plat.group(1) if m_plat else "none"] += 1
    team_dist[m_team.group(1) if m_team else "(none)"] += 1
    for a in auths:
        authority_dist[a] += 1

    fi = run(f"pkgutil --file-info {json.dumps(p)} 2>&1")
    m_pkg = re.search(r"pkg:\s*(\S+)", fi)
    pkg = m_pkg.group(1) if m_pkg else None
    pkg_dist[pkg or "(none)"] += 1

    nlink_dist[min(st.st_nlink, 20)] += 1
    if st.st_nlink > 1:
        inode_groups[(st.st_dev, st.st_ino)] += 1

    minos = None
    if i % 11 == 0:
        ot = run(f"otool -l {json.dumps(p)} 2>/dev/null | grep -A4 LC_BUILD_VERSION | head -6", timeout=10)
        mm = re.search(r"minos\s+(\S+)", ot)
        minos = mm.group(1) if mm else None
        minos_dist[minos or "none"] += 1

    rows.append({"path": p, "size": st.st_size, "mode": oct(st.st_mode & 0o7777),
                 "nlink": st.st_nlink, "mtime": int(st.st_mtime), "birthtime": int(st.st_birthtime),
                 "sig": sig, "identifier": m_id.group(1) if m_id else None,
                 "platform": m_plat.group(1) if m_plat else None,
                 "team": m_team.group(1) if m_team else None, "authorities": auths,
                 "pkg": pkg, "minos": minos, "archs": lipo})

res = {
    "host": run("sw_vers | tr '\\n' ' '"),
    "loadavg": [round(x, 2) for x in os.getloadavg()],
    "surface_count": len(paths),
    "arch_dist": dict(arch_dist.most_common(12)),
    "sig_dist": dict(sig_dist),
    "identifier_top": dict(ident.most_common(12)),
    "identifier_unique": len(ident),
    "shim_count_identifier_dt_xcode_select": ident.get("com.apple.dt.xcode_select.tool-shim-public", 0),
    "platform_dist": dict(platform_dist),
    "team_dist": dict(team_dist),
    "authority_dist": dict(authority_dist.most_common(10)),
    "pkg_dist": dict(pkg_dist.most_common(10)),
    "nlink_dist": {str(k): v for k, v in sorted(nlink_dist.items())},
    "hardlink_inode_groups": len(inode_groups),
    "hardlink_largest_group": max(inode_groups.values()) if inode_groups else 0,
    "minos_sample_dist": dict(minos_dist.most_common(8)),
    "rows": rows,
}
json.dump(res, open(os.path.join(HERE, "PROG-r2-macos-provenance-probe.json"), "w"), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != "rows"}, indent=1))
