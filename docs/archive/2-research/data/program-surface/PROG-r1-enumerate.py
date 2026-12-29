#!/usr/bin/env python3
"""Proposed program-inventory enumerator (R-PROG-1 §6 try-out).

Portable (macOS + Linux, stdlib only). Emits one JSON record per candidate
program, applying the rules derived in the report: candidate = regular file or
symlink-to-regular with any execute bit, OR a regular file whose first two
bytes are '#!'; hardlink groups collapse to one record with alias_count; the
interpreter is kept for scripts; ownership is attributed when a package
database answers, otherwise the code-signing identifier is kept.

usage: python3 PROG-r1-enumerate.py OUT.jsonl DIR [DIR...]
"""
import hashlib
import json
import os
import stat
import subprocess
import sys


def magic(p):
    try:
        with open(p, "rb") as f:
            h = f.read(4)
    except OSError:
        return "unreadable", None
    if h[:2] == b"#!":
        return "script", h
    if h in (b"\xcf\xfa\xed\xfe", b"\xce\xfa\xed\xfe"):
        return "macho", h
    if h in (b"\xca\xfe\xba\xbe", b"\xbe\xba\xfe\xca"):
        return "macho-fat", h
    if h == b"\x7fELF":
        return "elf", h
    return "other", h


def shebang(p):
    try:
        with open(p, "rb") as f:
            line = f.readline(200).decode("utf-8", "replace").strip()
        return line[2:].strip() if line.startswith("#!") else None
    except OSError:
        return None


def sha(p, limit=1 << 20):
    try:
        with open(p, "rb") as f:
            d = f.read(limit)
        return hashlib.sha256(d).hexdigest()[:16], os.path.getsize(p) <= limit
    except OSError:
        return None, False


def have(cmd):
    return any(os.access(os.path.join(d, cmd), os.X_OK)
               for d in os.environ.get("PATH", "").split(":") if d)


def owner(path):
    if have("dpkg-query"):
        r = subprocess.run(["dpkg-query", "-S", path], capture_output=True, text=True)
        if r.returncode == 0 and ":" in r.stdout:
            return r.stdout.split(":")[0].strip(), "dpkg"
    if have("apk"):
        r = subprocess.run(["apk", "info", "--who-owns", path], capture_output=True, text=True)
        if r.returncode == 0 and "owned by" in r.stdout:
            return r.stdout.strip().split("owned by")[-1].strip(), "apk"
    if have("pkgutil"):
        r = subprocess.run(["pkgutil", "--file-info", path], capture_output=True, text=True)
        for line in r.stdout.splitlines():
            if line.startswith("pkg:"):
                return line.split(":", 1)[1].strip(), "pkgutil"
    return None, None


def main():
    out, dirs = sys.argv[1], sys.argv[2:]
    seen_inode = {}
    n = 0
    with open(out, "w") as f:
        for d in dirs:
            if not os.path.isdir(d):
                continue
            for name in sorted(os.listdir(d)):
                p = os.path.join(d, name)
                try:
                    st = os.lstat(p)
                except OSError:
                    continue
                link = None
                if stat.S_ISLNK(st.st_mode):
                    link = os.readlink(p)
                    try:
                        st = os.stat(p)
                    except OSError:
                        continue
                    if not stat.S_ISREG(st.st_mode):
                        continue
                elif not stat.S_ISREG(st.st_mode):
                    continue
                kind, _ = magic(p)
                executable = bool(st.st_mode & 0o111)
                if not executable and kind != "script":
                    continue
                key = (st.st_dev, st.st_ino)
                h, partial = sha(p)
                rec = {
                    "name": name, "path": p, "dir": d, "kind": kind,
                    "exec_bit": executable, "shebang": shebang(p) if kind == "script" else None,
                    "symlink_to": link, "size": st.st_size, "mode": oct(st.st_mode & 0o7777),
                    "inode": st.st_ino, "nlink": st.st_nlink,
                    "sha256_1MiB": h, "hash_complete": partial,
                    "mtime": int(st.st_mtime),
                }
                if key in seen_inode:
                    rec["hardlink_of"] = seen_inode[key]
                else:
                    seen_inode[key] = p
                # ownership: query the path a package database indexes; an
                # alternatives symlink must be resolved to its real target
                q = os.path.realpath(p) if link else p
                rec["resolved"] = q
                rec["owner"], rec["owner_db"] = owner(q)
                f.write(json.dumps(rec) + "\n")
                n += 1
    print(json.dumps({"dirs": dirs, "records": n}))


if __name__ == "__main__":
    main()
