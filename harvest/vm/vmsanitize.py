#!/usr/bin/env python3
"""harvest/vm/vmsanitize.py — strip credential material from the VM snapshot (protocol 32 §5.6).

The VM is a real OS: the unit/`etc` tars carry the guest's own credential files (SSH host
private keys, machine-id, any *.key/*.keytab, shadow-family files).  A snapshot must never
store secret material, so those files are deleted after extraction and recorded in
os/redacted.json (path + bytes + sha256 fingerprint before deletion, never the content).

Documentation trees (os/docs, os/info, programs/*/docs, programs/*/help) are NOT touched:
example keys shipped in a package's documentation are public text.

usage: vmsanitize.py <snapshot-dir>
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys
import time

SECRET_BASENAMES = {"shadow", "shadow-", "gshadow", "gshadow-", "opasswd", "machine-id",
                    "shadow.bak"}
SECRET_SUFFIX = (".key", ".keytab", ".p12", ".pfx", ".jks", ".der")
KEY_RE = re.compile(r"^(ssh_host_.*_key|id_(rsa|ed25519|ecdsa|dsa)(\..*)?|.*_key)$")
# trees that are documentation / public surface and are never redacted
SKIP_PREFIXES = ("os/docs", "os/info", "os/completions", "programs", "os/man", "raw")


def is_secret(path_rel, base):
    if base in SECRET_BASENAMES:
        return "shadow/machine-id family"
    if KEY_RE.match(base) and not base.endswith(".pub"):
        return "private key file"
    if base.endswith(SECRET_SUFFIX):
        return "key material (" + base.rsplit(".", 1)[-1] + ")"
    if "/ssl/private" in path_rel or "/pki/private" in path_rel:
        return "private certificate store"
    return None


def sanitize_tar(tarp, redacted):
    """Rewrite a tar without secret members (same member metadata); returns members removed."""
    import tarfile
    if not os.path.isfile(tarp):
        return
    removed = []
    tmp = tarp + ".tmp"
    with tarfile.open(tarp) as tf, tarfile.open(tmp, "w") as out:
        for m in tf.getmembers():
            base = os.path.basename(m.name.rstrip("/"))
            why = is_secret(m.name, base) if m.isfile() else None
            if why:
                h = hashlib.sha256(tf.extractfile(m).read()).hexdigest()
                removed.append({"path": os.path.relpath(tarp, os.path.dirname(os.path.dirname(os.path.dirname(tarp)))) + ":" + m.name,
                                "reason": why + " (tar member)", "bytes": m.size, "sha256": h})
                continue
            if m.isfile():
                out.addfile(m, tf.extractfile(m))
            else:
                out.addfile(m)
    os.replace(tmp, tarp)
    redacted.extend(removed)


def prune_empty(snap):
    """Zero-byte files in the unattached doc corpora carry nothing (upstream packages ship
    empty AUTHORS/NEWS files, e.g. libnsl in Arch Linux ARM) and fail the structural zero-byte
    check: drop them from os/{docs,info,help,completions} and record what was dropped in
    os/zero-byte-removed.json.  Program help forms are NOT pruned: an empty `<n>.out`/`<n>.err`
    is the real output of a help form (its exit code stays in `<n>.rc`)."""
    roots = ["os/docs", "os/info", "os/help", "os/completions"]
    pruned = []
    empty_hash = hashlib.sha256(b"").hexdigest()
    def walk(root):
        for dp, _dn, fn in os.walk(root):
            for f in fn:
                fp = os.path.join(dp, f)
                if os.path.islink(fp) or not os.path.isfile(fp):
                    continue
                if os.path.getsize(fp) == 0:
                    pruned.append({"path": os.path.relpath(fp, snap), "bytes": 0, "sha256": empty_hash})
                    os.unlink(fp)
    for r in roots:
        p = os.path.join(snap, r)
        if os.path.isdir(p):
            walk(p)
    out = {"snapshot": os.path.basename(snap),
           "pruned_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "rule": "zero-byte files in the unattached doc corpora carry no content and are dropped (recorded here); program help forms are kept (an empty output is a real capture)",
           "count": len(pruned), "removed": sorted(pruned, key=lambda x: x["path"])}
    with open(os.path.join(snap, "os", "zero-byte-removed.json"), "w") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    for r in out["removed"]:
        print("pruned zero-byte: %s" % r["path"])
    print("prune: %d zero-byte doc/help files removed -> os/zero-byte-removed.json" % len(pruned))


def main():
    snap = os.path.abspath(sys.argv[1].rstrip("/"))
    redacted = []
    for dp, dn, fn in os.walk(snap):
        rel_dir = os.path.relpath(dp, snap)
        if any(rel_dir == p or rel_dir.startswith(p + os.sep) for p in SKIP_PREFIXES):
            dn[:] = []
            continue
        for f in fn:
            fp = os.path.join(dp, f)
            if os.path.islink(fp) or not os.path.isfile(fp):
                continue
            rel = os.path.relpath(fp, snap)
            why = is_secret(rel, f)
            if not why:
                continue
            h = hashlib.sha256()
            with open(fp, "rb") as fh:
                for b in iter(lambda: fh.read(1 << 20), b""):
                    h.update(b)
            redacted.append({"path": rel, "reason": why, "bytes": os.path.getsize(fp),
                             "sha256": h.hexdigest()})
            os.unlink(fp)
    # archives under os/system/etc-extra keep a copy of the same /etc files: rewrite them too
    for dp, _dn, fn in os.walk(os.path.join(snap, "os", "system")):
        for f in fn:
            if f.endswith(".tar"):
                sanitize_tar(os.path.join(dp, f), redacted)
    rj = os.path.join(snap, "os", "redacted.json")
    if os.path.isfile(rj):           # keep the record of earlier passes (idempotent re-runs)
        try:
            prev = {r["path"]: r for r in json.load(open(rj)).get("redacted", [])}
            for k in list(prev):                 # prune entries no longer secret under the rule
                if ":" not in k and not is_secret(k, os.path.basename(k)):
                    del prev[k]
            for r in redacted:
                prev.setdefault(r["path"], r)
            redacted = list(prev.values())
        except Exception:
            pass
    out = {"snapshot": os.path.basename(snap), "sanitized_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "rule": "credential material deleted; path + sha256 fingerprint only (protocol 32 §5.6)",
           "count": len(redacted), "redacted": sorted(redacted, key=lambda x: x["path"])}
    with open(rj, "w") as f:
        json.dump(out, f, indent=1)
        f.write("\n")
    for r in out["redacted"]:
        print("redacted: %s (%s)" % (r["path"], r["reason"]))
    print("sanitize: %d credential files removed -> os/redacted.json" % len(redacted))
    prune_empty(snap)


if __name__ == "__main__":
    main()
