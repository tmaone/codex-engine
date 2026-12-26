#!/usr/bin/env python3
"""2-R49 — organize an OS-services snapshot: raw capture -> snapshot layout + services.jsonl.

usage: organize_services.py <snapshot-dir>

Layout written:  units/  (unit / plist / init trees, extracted from raw/units/units.tar)
                 etc/    (etc-tree.tsv, etc-dirs.txt, files/ = non-restricted content <= 64 KiB)
                 enum/ knobs/ cron/ meta/
                 services.jsonl   parsed service definitions (harvest/parse_services.py)
                 _snapshot.json   summary (counts, tools, etc stats)
                 manifest.json    every file: bytes + sha256
"""
from __future__ import annotations

import hashlib
import json
import os
import shutil
import sys
import tarfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import parse_services as PS  # noqa: E402


def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


def safe_rel(name):
    parts = [p for p in name.replace('\\', '/').split('/') if p not in ('', '.')]
    if any(p == '..' for p in parts):
        return None
    return '/'.join(parts)


def extract_tar(tarp, dst):
    n = {'files': 0, 'dirs': 0, 'symlinks': 0, 'skipped': 0}
    if not os.path.isfile(tarp):
        return n
    with tarfile.open(tarp) as tf:
        for m in tf:
            rel = safe_rel(m.name)
            if not rel:
                n['skipped'] += 1
                continue
            out = os.path.join(dst, rel)
            if m.isdir():
                os.makedirs(out, exist_ok=True)
                n['dirs'] += 1
            elif m.issym() or m.islnk():
                os.makedirs(os.path.dirname(out), exist_ok=True)
                if os.path.lexists(out):
                    os.unlink(out)
                os.symlink(m.linkname, out)
                n['symlinks'] += 1
            elif m.isfile():
                os.makedirs(os.path.dirname(out), exist_ok=True)
                src = tf.extractfile(m)
                if src is None:
                    n['skipped'] += 1
                    continue
                with open(out, 'wb') as f:
                    shutil.copyfileobj(src, f)
                n['files'] += 1
            else:
                n['skipped'] += 1
    return n


def overlay_tar(tarp, dst):
    """Extract only the regular files of a tar over existing entries (2-R59: NixOS unit files
    are symlinks into /nix/store in units.tar; raw/units/units-content.tar carries their
    contents and replaces the symlinks)."""
    n = {'files': 0, 'skipped': 0}
    if not os.path.isfile(tarp):
        return n
    with tarfile.open(tarp) as tf:
        for m in tf:
            rel = safe_rel(m.name)
            if not rel or not m.isfile():
                continue
            out = os.path.join(dst, rel)
            d = os.path.dirname(out)
            try:
                os.makedirs(d, exist_ok=True)
            except (FileExistsError, NotADirectoryError):
                # a symlink (into /nix/store, dangling on the host) sits where a directory is
                # needed: replace it with a real directory
                if os.path.islink(d):
                    os.unlink(d)
                os.makedirs(d, exist_ok=True)
            if os.path.lexists(out):
                os.unlink(out)
            src = tf.extractfile(m)
            if src is None:
                n['skipped'] += 1
                continue
            with open(out, 'wb') as f:
                shutil.copyfileobj(src, f)
            n['files'] += 1
    return n


def force_cp(src, dst):
    """copy over a read-only destination (docker cp preserves 0400 files: sudoers, proc files)."""
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    if os.path.lexists(dst):
        try:
            os.chmod(dst, 0o644)
        except OSError:
            pass
        try:
            os.unlink(dst)
        except OSError:
            return
    shutil.copyfile(src, dst)
    try:
        os.chmod(dst, 0o644)
    except OSError:
        pass


def force_copytree(src, dst):
    for root, _dirs, fnames in os.walk(src):
        rel = os.path.relpath(root, src)
        for fn in fnames:
            s = os.path.join(root, fn)
            if os.path.islink(s) or not os.path.isfile(s):
                continue
            force_cp(s, os.path.join(dst, rel, fn) if rel != '.' else os.path.join(dst, fn))


def restricted_of(path):
    """Credential material: hash only, content never stored. CA .pem bundles are public."""
    b = os.path.basename(path)
    if b in ('shadow', 'shadow-', 'gshadow', 'gshadow-', 'opasswd', 'machine-id', 'shadow.bak'):
        return 1
    if b.endswith(('.key', '.keytab', '.p12', '.pfx', '.jks')):
        return 1
    if b.startswith('ssh_host_') and b.endswith('_key'):
        return 1
    if b.startswith(('id_rsa', 'id_ed25519', 'id_ecdsa', 'id_dsa')):
        return 1
    if '/ssl/private' in path or '/pki/private' in path or '/private/' in path:
        return 1
    return 0


def parse_os_release(text):
    d = {}
    for line in (text or '').splitlines():
        if '=' in line and not line.startswith('#'):
            k, v = line.split('=', 1)
            d[k.strip()] = v.strip().strip('"')
    return d


def main():
    snap = os.path.abspath(sys.argv[1].rstrip('/'))
    raw = os.path.join(snap, 'raw')
    for sub in ('units', 'etc', 'enum', 'knobs', 'cron', 'meta'):
        os.makedirs(os.path.join(snap, sub), exist_ok=True)

    # raw/units/units.tar -> units/  (systemd unit trees, launchd plists, openrc init.d, cron.d)
    ext = extract_tar(os.path.join(raw, 'units', 'units.tar'), os.path.join(snap, 'units'))
    # nixos (2-R59): dereferenced unit file contents (units are symlinks into /nix/store)
    cext = overlay_tar(os.path.join(raw, 'units', 'units-content.tar'), os.path.join(snap, 'units'))
    if cext['files']:
        ext['content_files'] = cext['files']
    for f in ('dirs.txt', 'listing.txt'):
        src = os.path.join(raw, 'units', f)
        if os.path.isfile(src):
            shutil.copyfile(src, os.path.join(snap, 'units', f))
    # direct copies: etc tree, enum outputs, knobs, cron
    for sub in ('enum', 'knobs', 'cron', 'meta'):
        src = os.path.join(raw, sub)
        if os.path.isdir(src):
            for n in sorted(os.listdir(src)):
                s, d = os.path.join(src, n), os.path.join(snap, sub, n)
                if os.path.isdir(s):
                    force_copytree(s, d)
                else:
                    force_cp(s, d)
    src = os.path.join(raw, 'etc')
    for n in ('etc-tree.tsv', 'etc-dirs.txt'):
        s = os.path.join(src, n)
        if os.path.isfile(s):
            force_cp(s, os.path.join(snap, 'etc', n))
    if os.path.isdir(os.path.join(src, 'files')):
        force_copytree(os.path.join(src, 'files'), os.path.join(snap, 'etc', 'files'))

    fam = (PS.read(os.path.join(raw, 'meta', 'family.txt')) or 'unknown').strip()
    # supplemental capture (alpine: OpenRC installed in a throwaway container, raw-supp/)
    supp = None
    rsupp = os.path.join(snap, 'raw-supp')
    if os.path.isdir(rsupp):
        ext2 = extract_tar(os.path.join(rsupp, 'units', 'units.tar'), os.path.join(snap, 'supp', 'units'))
        for sub in ('enum', 'knobs', 'cron', 'meta', 'etc'):
            s = os.path.join(rsupp, sub)
            if os.path.isdir(s):
                force_copytree(s, os.path.join(snap, 'supp', sub))
        supp = {'source': 'raw-supp', 'units_extract': ext2,
                'apk': (PS.read(os.path.join(snap, 'servicelog', 'supp-apk.log')) or '').strip().splitlines()[-1:]}
    # services
    fam2, recs = PS.build(snap)
    supp_recs = []
    if supp:
        supp_recs = PS.openrc_records(fam, os.path.join(snap, 'supp', 'units'), os.path.basename(snap))
        for r in supp_recs:
            r['supplemental'] = True
        recs = recs + supp_recs
        supp['services'] = len(supp_recs)
    with open(os.path.join(snap, 'services.jsonl'), 'w', encoding='utf-8') as f:
        for r in recs:
            f.write(json.dumps(r, ensure_ascii=False) + '\n')
    counts = PS.counts(recs)
    if supp:
        counts['supplemental'] = len(supp_recs)

    # etc tree stats
    rows = []
    tree = os.path.join(snap, 'etc', 'etc-tree.tsv')
    restricted = 0
    bytes_total = 0
    link_targets = 0
    top = {}
    if os.path.isfile(tree):
        for line in open(tree, encoding='utf-8', errors='replace'):
            p = line.rstrip('\n').split('\t')
            if len(p) < 7:
                continue
            path, typ, size = p[0], p[1], int(p[2] or 0)
            rest = restricted_of(path)
            restricted += rest
            if typ == 'f':
                bytes_total += size
            else:
                link_targets += 1
            p[6] = str(rest)
            if rest:
                # never keep content of credential material (drop a copy the capture made)
                cf = os.path.join(snap, 'etc', 'files', path.lstrip('/'))
                if os.path.isfile(cf):
                    try:
                        os.unlink(cf)
                    except OSError:
                        pass
            parts = path.split('/')
            t = parts[2] if len(parts) > 2 else ''
            top[t] = top.get(t, 0) + 1
            rows.append(p)
    if os.path.isfile(tree) and rows:
        with open(tree, 'w', encoding='utf-8') as f:
            for p in rows:
                f.write('\t'.join(p) + '\n')
    tools = {}
    tp = os.path.join(snap, 'meta', 'tools.txt')
    if os.path.isfile(tp):
        for line in open(tp):
            p = line.rstrip('\n').split('\t')
            if len(p) >= 2:
                tools[p[0]] = p[1]

    osr = {}
    for cand in ('os-release', 'os-release-usrlib'):
        p = os.path.join(snap, 'meta', cand)
        if os.path.isfile(p):
            osr = parse_os_release(PS.read(p))
            break
    image = ''
    ip = os.path.join(snap, '_image.txt')
    if os.path.isfile(ip):
        image = PS.read(ip).strip()

    summary = {
        'protocol': '25 §3 (system configuration landscape) / 22 §6 layout',
        'round': '2-R49 Part B (OS-services landscape)',
        'snapshot': os.path.basename(snap),
        'family': fam,
        'os_release': osr,
        'image': image,
        'captured_at': (PS.read(os.path.join(snap, 'meta', 'finished')) or '').strip(),
        'organized_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
        'tools': tools,
        'units_extract': ext,
        'unit_dirs': [d for d in (PS.read(os.path.join(snap, 'raw', 'units', 'dirs.txt')) or '').split('\n') if d],
        'services': counts,
        'supplement': supp,
        'etc': {
            'entries': len(rows),
            'files': sum(1 for r in rows if r[1] == 'f'),
            'symlinks': sum(1 for r in rows if r[1] == 'l'),
            'bytes': bytes_total,
            'restricted': restricted,
            'top_dirs': dict(sorted(top.items(), key=lambda kv: -kv[1])[:25]),
            'content_copied': sum(
                1 for _r, _d, fs in os.walk(os.path.join(snap, 'etc', 'files')) for _f in fs),
        },
        'enum_files': sorted(os.listdir(os.path.join(snap, 'enum'))) if os.path.isdir(os.path.join(snap, 'enum')) else [],
        'knob_files': sorted(os.listdir(os.path.join(snap, 'knobs'))) if os.path.isdir(os.path.join(snap, 'knobs')) else [],
        'cron_files': sorted(os.listdir(os.path.join(snap, 'cron'))) if os.path.isdir(os.path.join(snap, 'cron')) else [],
    }
    json.dump(summary, open(os.path.join(snap, '_snapshot.json'), 'w'), indent=1)

    # manifest
    files = []
    for root, _dirs, fnames in os.walk(snap):
        for fn in sorted(fnames):
            p = os.path.join(root, fn)
            rel = os.path.relpath(p, snap)
            if rel in ('manifest.json',) or rel.startswith('servicelog/'):
                continue
            if os.path.islink(p) or not os.path.isfile(p):
                continue
            try:
                files.append({'path': rel, 'bytes': os.path.getsize(p), 'sha256': sha256(p)})
            except OSError:
                continue
    json.dump({'snapshot': os.path.basename(snap), 'files': len(files),
               'bytes': sum(f['bytes'] for f in files), 'entries': files},
              open(os.path.join(snap, 'manifest.json'), 'w'), indent=1)
    print(json.dumps({'family': fam, 'services': counts['total'],
                      'by_manager': counts['by_manager'], 'etc_entries': len(rows),
                      'manifest_files': len(files)}, indent=1))


if __name__ == '__main__':
    main()
