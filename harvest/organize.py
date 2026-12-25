#!/usr/bin/env python3
"""Organize a family's raw harvest into the dataset layout (spec 22 §6).

usage: organize.py <snapshot-dir> [--family NAME]
Reads  <snap>/raw/...  Writes programs/<name>/..., os/..., programs.jsonl, _snapshot.json
"""
import json, os, re, shutil, sys, tarfile, hashlib, datetime, subprocess, glob

def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()

def norm_os_release(p):
    d = {}
    for line in open(p, encoding='utf-8', errors='replace'):
        if '=' in line:
            k, v = line.rstrip('\n').split('=', 1)
            d[k] = v.strip('"')
    return d

def main():
    snap = sys.argv[1].rstrip('/')
    raw = os.path.join(snap, 'raw')
    meta = os.path.join(raw, 'meta')
    osr = norm_os_release(os.path.join(meta, 'os-release'))
    fam = osr.get('ID', 'unknown')
    ver = osr.get('VERSION_ID', osr.get('BUILD_ID', 'rolling'))
    arch = os.uname().machine if False else None
    forms = [l.rstrip('\n') for l in open(os.path.join(meta, 'forms.txt'))]

    started = open(os.path.join(meta, 'started')).read().strip()
    finished = open(os.path.join(meta, 'finished')).read().strip() if os.path.exists(os.path.join(meta, 'finished')) else ''

    # --- programs: path, name, real, dev:ino, size, mode ---
    def read_tsv(p):
        rows = []
        if not os.path.exists(p):
            return rows
        for line in open(p, encoding='utf-8', errors='replace'):
            parts = line.rstrip('\n').split('\t')
            if len(parts) >= 6:
                rows.append(parts)
        return rows

    before = read_tsv(os.path.join(raw, 'programs_before.tsv'))
    after = read_tsv(os.path.join(raw, 'programs_after.tsv'))
    before_names = {r[1] for r in before}
    owners = {}
    if os.path.exists(os.path.join(raw, 'owners.tsv')):
        for line in open(os.path.join(raw, 'owners.tsv'), encoding='utf-8', errors='replace'):
            parts = line.rstrip('\n').split('\t')
            if len(parts) >= 2:
                owners[parts[0]] = parts[1]

    # extract tars once into raw/_x
    # Symlinked man pages (uutils `rust-*-` aliases, gcc `*-gnu-*` aliases, POSIX `.2const`/`.3`
    # pages) are stored by tar as SYMLINK members pointing at the real page in the same tree.  The
    # baseline skipped every non-regular member, which silently dropped 2,232 man pages on Ubuntu
    # 26.04 (man2 860 -> 498).  Symlinks/hardlinks inside the corpus are therefore dereferenced:
    # the content of the target member is written under the link's name (same for `tar -h`).
    xdir = os.path.join(raw, '_x')
    os.makedirs(xdir, exist_ok=True)
    for t in sorted(os.listdir(os.path.join(raw, 'tar'))):
        if t.endswith('.tar'):
            links = []
            done = {}            # archive name -> extracted path
            with tarfile.open(os.path.join(raw, 'tar', t)) as tf:
                for m in tf:
                    if m.isfile():
                        dstp = os.path.join(xdir, m.name.lstrip('./'))
                        os.makedirs(os.path.dirname(dstp), exist_ok=True)
                        src = tf.extractfile(m)
                        if src is None:
                            continue
                        with open(dstp, 'wb') as out:
                            shutil.copyfileobj(src, out)
                        done[m.name] = dstp
                    elif m.issym() or m.islnk():
                        # symlink: relative to the member's directory; hardlink: archive-root path
                        tgt = (os.path.normpath(os.path.join(os.path.dirname(m.name), m.linkname))
                               if m.issym() else m.linkname)
                        links.append((m.name, tgt.lstrip('./')))
                # second pass: resolve link chains against extracted regular members
                linkmap = dict(links)
                for name, tgt in links:
                    seen = 0
                    while tgt not in done and seen < 8:
                        nxt = linkmap.get(tgt)
                        if not nxt:
                            break
                        tgt = nxt
                        seen += 1
                    if tgt not in done:
                        continue          # a link to a file outside the corpus (.so, dir): skip
                    dstp = os.path.join(xdir, name.lstrip('./'))
                    os.makedirs(os.path.dirname(dstp), exist_ok=True)
                    try:
                        shutil.copyfile(done[tgt], dstp)
                    except shutil.SameFileError:
                        # host fs is case-insensitive: PAM.7.gz and pam.7.gz are one file here
                        continue
                    done[name] = dstp

    manroot = os.path.join(xdir, 'usr', 'share', 'man')
    man_index = {}
    man_short = {}
    if os.path.isdir(manroot):
        for sec in os.listdir(manroot):
            d = os.path.join(manroot, sec)
            if not os.path.isdir(d):
                continue
            for f in os.listdir(d):
                if not os.path.isfile(os.path.join(d, f)):
                    continue
                # name.1 / name.1.gz / name.1x / name.n (macOS Tcl) / name.ntcl
                m = re.match(r'^(.*?)(\.(?:[0-9][a-z0-9]*|ntcl|n))((?:\.(?:gz|bz2|xz|zst|lzma))?)$', f)
                if not m:
                    continue
                base = m.group(1)
                man_index.setdefault(base, []).append(os.path.join(d, f))
                # fallback key for dotted program names (binhex.pl.1 -> binhex.pl) and
                # legacy short names (perl5.34.1 -> perl5)
                if '.' in base:
                    man_short.setdefault(base.split('.')[0], []).append(os.path.join(d, f))

    comp_root = os.path.join(xdir, 'usr', 'share')
    doc_root = os.path.join(xdir, 'usr', 'share', 'doc')

    progs_dir = os.path.join(snap, 'programs')
    os_dir = os.path.join(snap, 'os')
    os.makedirs(progs_dir, exist_ok=True)
    for sub in ['man', 'info', 'completions', 'docs', 'man-index', 'descriptions', 'package-db', 'licences']:
        os.makedirs(os.path.join(os_dir, sub), exist_ok=True)

    # unique by name (first path wins)
    byname = {}
    for path, name, real, ino, size, mode in after:
        byname.setdefault(name, {'paths': [], 'real': real, 'ino': ino, 'size': int(size), 'mode': mode})
        byname[name]['paths'].append(path)

    records = []
    for name, info in sorted(byname.items()):
        pdir = os.path.join(progs_dir, name)
        os.makedirs(pdir, exist_ok=True)
        real = info['real']
        try:
            digest = sha256(real)
        except OSError:
            digest = None
        owner = owners.get(real, '')
        rec = {
            'name': name, 'paths': info['paths'], 'real_path': real, 'inode': info['ino'],
            'size': info['size'], 'mode': info['mode'], 'sha256': digest,
            'class': 'system-internal' if any(p.startswith(('/usr/libexec', '/usr/lib/')) for p in info['paths']) else 'user-facing',
            'in_path': any(p.split('/')[1] in ('bin', 'sbin') or p.startswith(('/usr/bin', '/usr/sbin')) for p in info['paths']),
            'added_for_docs': name not in before_names,
            'owner': owner.strip(),
            'docs': {'man': [], 'completions': [], 'doc_dir': None, 'whatis': None},
            'help': {'forms': 0, 'any_help_like': None},
        }
        # man files (exact name, else dotted/short fallback)
        for mp in (man_index.get(name) or man_short.get(name, [])):
            rel = os.path.relpath(mp, manroot)
            dst = os.path.join(pdir, 'man', rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(mp, dst)
            rec['docs']['man'].append(rel)
        # help capture
        hdir = os.path.join(raw, 'help', name)
        if os.path.isdir(hdir):
            hout = os.path.join(pdir, 'help')
            os.makedirs(hout, exist_ok=True)
            for f in sorted(os.listdir(hdir)):
                shutil.copyfile(os.path.join(hdir, f), os.path.join(hout, f))
            rec['help']['forms'] = len([f for f in os.listdir(hdir) if f.endswith('.rc')])
        # completions by name
        comp_cands = ['usr/share/bash-completion/completions', 'usr/share/zsh/site-functions',
                      'usr/share/zsh/functions/Completion',
                      'usr/share/fish/vendor_completions.d', 'usr/share/fish/completions']
        for g in sorted(glob.glob(os.path.join(xdir, 'usr/share/zsh/*/functions'))):
            rel = os.path.relpath(g, xdir)
            if rel not in comp_cands:
                comp_cands.append(rel)          # macOS: zsh 5.9 keeps its completion functions here
        for cr in comp_cands:
            cd = os.path.join(xdir, cr)
            if not os.path.isdir(cd):
                continue
            for root, _dirs, files in os.walk(cd):
                for f in files:
                    if f in (name, '_' + name, name + '.fish', name + '.bash', name + '.zsh'):
                        dst = os.path.join(pdir, 'completions', os.path.basename(root), f)
                        os.makedirs(os.path.dirname(dst), exist_ok=True)
                        shutil.copyfile(os.path.join(root, f), dst)
                        rec['docs']['completions'].append(os.path.relpath(dst, pdir))
        # docs dir by package name (dpkg/rpm owner naming: take first token)
        pkg = owner.strip().split()[0] if owner.strip() else ''
        if pkg and os.path.isdir(os.path.join(doc_root, pkg)):
            dst = os.path.join(pdir, 'docs')
            shutil.copytree(os.path.join(doc_root, pkg), dst, dirs_exist_ok=True)
            rec['docs']['doc_dir'] = pkg
        with open(os.path.join(pdir, 'meta.json'), 'w', encoding='utf-8') as f:
            json.dump(rec, f, indent=1)
        records.append(rec)
        if len(records) % 200 == 0:
            print('programs:', len(records), flush=True)

    with open(os.path.join(snap, 'programs.jsonl'), 'w', encoding='utf-8') as f:
        for r in records:
            f.write(json.dumps(r, ensure_ascii=False) + '\n')

    # ---- os/ : unattached corpora ----
    # all man pages (complete corpus, keep relative path)
    if os.path.isdir(manroot):
        dst = os.path.join(os_dir, 'man')
        shutil.copytree(manroot, dst, dirs_exist_ok=True)
    for src, sub in [(os.path.join(xdir, 'usr', 'share', 'info'), 'info'),
                     (os.path.join(xdir, 'usr', 'share', 'doc'), 'docs'),
                     (os.path.join(xdir, 'usr', 'share', 'help'), 'docs')]:
        if os.path.isdir(src):
            shutil.copytree(src, os.path.join(os_dir, sub, os.path.basename(src)), dirs_exist_ok=True)
    for f in ['whatis', 'index.db', 'whatis.db']:
        p = os.path.join(meta, f)
        if os.path.exists(p):
            shutil.copyfile(p, os.path.join(os_dir, 'man-index', f))
    for f in ['packages.tsv', 'descriptions.tsv', 'licenses.tsv', 'pkg-info.txt', 'dpkg-status.txt', 'nix-profile.txt', 'world.txt', 'pkgdirs.txt', 'pkgmgr', 'os-release', 'uname']:
        p = os.path.join(meta, f)
        if os.path.exists(p):
            shutil.copyfile(p, os.path.join(os_dir, 'package-db' if 'pkg' in f or 'dpkg' in f or 'world' in f or f in ('packages.tsv', 'descriptions.tsv', 'licenses.tsv') else 'descriptions', f))
    summary = {
        'family': fam, 'os_release': osr, 'harvest_started': started, 'harvest_finished': finished,
        'arch': os.uname().machine if False else 'aarch64',
        'programs_total': len(records),
        'programs_unique_names': len(byname),
        'programs_added_for_docs': sum(1 for r in records if r['added_for_docs']),
        'programs_system_internal': sum(1 for r in records if r['class'] == 'system-internal'),
        'man_files': sum(len(r['docs']['man']) for r in records),
        'with_man': sum(1 for r in records if r['docs']['man']),
        'with_help_capture': sum(1 for r in records if r['help']['forms']),
    }
    with open(os.path.join(snap, '_snapshot.json'), 'w', encoding='utf-8') as f:
        json.dump(summary, f, indent=1)
    print(json.dumps(summary, indent=1))

if __name__ == '__main__':
    main()
