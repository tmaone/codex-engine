#!/usr/bin/env python3
"""Organize a NixOS family's raw harvest into the dataset layout (spec 22 §6).

usage: organize-nixos.py <snapshot-dir>

Variant of organize.py for the NixOS family. Differences (all documented in
docs/2-research/data/program-surface/R-PROG-DATASET-nixos.md):
  * the image (nixos/nix:latest) ships no /etc/os-release -> synthesized NixOS identity recorded;
  * the baseline set is before-census ∪ the image's own default profile
    (programs_before_profile.tsv) ∪ the frame installed by prep-nixos.sh (programs_frame.tsv,
    NixOS environment.corePackages + defaultPackages); only the doc packages are added_for_docs;
  * owner/package/version are derived from the /nix/store path (<hash>-<name>-<version>), since
    there is no package DB; store_path is recorded;
  * in_path is true for the profile bin dirs (/root/.nix-profile/bin, /nix/var/nix/profiles/…,
    /run/current-system/sw/bin) as well as /bin, /sbin, /usr/bin, /usr/sbin.
Everything else (layout, man/help/docs collection, os/, programs.jsonl) is organize.py's logic.
"""
import json, os, re, shutil, sys, tarfile, hashlib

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

def read_lines(p):
    if not os.path.exists(p):
        return []
    return [l.strip() for l in open(p, encoding='utf-8', errors='replace') if l.strip()]

def nix_owner(real):
    """'<hash>-<name>-<version>...' -> (store_path, store_name, package, version)."""
    m = re.match(r'^(/nix/store/[a-z0-9]{32}-([^/]+))(?:/.*)?$', real)
    if not m:
        return '', '', '', ''
    name = m.group(2)
    segs = name.split('-')
    pkg, ver = name, ''
    for i, s in enumerate(segs):
        if s[:1].isdigit():
            pkg, ver = '-'.join(segs[:i]), '-'.join(segs[i:])
            break
    return m.group(1), name, pkg, ver

def main():
    snap = sys.argv[1].rstrip('/')
    fam_override = None
    if '--family' in sys.argv:
        fam_override = sys.argv[sys.argv.index('--family') + 1]
    raw = os.path.join(snap, 'raw')
    meta = os.path.join(raw, 'meta')
    osr_path = os.path.join(meta, 'os-release')
    channel = {}
    for line in read_lines(os.path.join(meta, 'nix-channel.txt')):
        if '=' in line:
            k, v = line.split('=', 1)
            channel[k] = v
    if os.path.exists(osr_path):
        osr = norm_os_release(osr_path)
    else:
        osr = {
            'ID': 'nixos',
            'VERSION_ID': channel.get('channel_version', 'unstable'),
            'PRETTY_NAME': 'NixOS (nixos/nix:latest image + NixOS base-system profile; no /etc/os-release in image)',
            'VERSION_CODENAME': 'nixpkgs-unstable channel ' + channel.get('channel_revision', '?'),
            '_synthesized': 'true',
            '_note': 'nixos/nix image (dockerTools.buildLayeredImage of NixOS/nix docker.nix) ships no /etc/os-release',
        }
    fam = fam_override or 'nixos'
    forms = [l.rstrip('\n') for l in open(os.path.join(meta, 'forms.txt'))]

    started = open(os.path.join(meta, 'started')).read().strip()
    finished = open(os.path.join(meta, 'finished')).read().strip() if os.path.exists(os.path.join(meta, 'finished')) else ''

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
    before_profile = read_tsv(os.path.join(raw, 'programs_before_profile.tsv'))
    after = read_tsv(os.path.join(raw, 'programs_after.tsv'))
    image_names = {r[1] for r in before} | {r[1] for r in before_profile}
    doc_pkgs = set(read_lines(os.path.join(meta, 'nix-doc-packages.txt')))
    # content hashes of store files, computed in-container (prep-nixos.sh 2b): real -> (bytes, sha256)
    sha_map = {}
    for line in read_lines(os.path.join(meta, 'nix-sha256.tsv')):
        p = line.split('\t')
        if len(p) >= 3:
            sha_map[p[0]] = (int(p[1]), p[2])

    def pkgname(line):
        """'coreutils-full-9.12' -> 'coreutils-full' (same split as nix_owner)."""
        segs = line.split('-')
        for i, s in enumerate(segs):
            if s[:1].isdigit():
                return '-'.join(segs[:i])
        return line
    init_pkgs = {pkgname(l) for l in read_lines(os.path.join(meta, 'nix-profile-initial.txt'))
                 if l and not l.startswith('evaluation')}
    prof_pkgs = {pkgname(l) for l in read_lines(os.path.join(meta, 'nix-profile-packages.txt'))
                 if l and not l.startswith('evaluation')}

    xdir = os.path.join(raw, '_x')
    os.makedirs(xdir, exist_ok=True)
    for t in sorted(os.listdir(os.path.join(raw, 'tar'))):
        if t.endswith('.tar'):
            with tarfile.open(os.path.join(raw, 'tar', t)) as tf:
                for m in tf:
                    if not m.isfile():
                        continue
                    dstp = os.path.join(xdir, m.name.lstrip('./'))
                    os.makedirs(os.path.dirname(dstp), exist_ok=True)
                    src = tf.extractfile(m)
                    if src is None:
                        continue
                    with open(dstp, 'wb') as out:
                        shutil.copyfileobj(src, out)

    manroot = os.path.join(xdir, 'usr', 'share', 'man')
    man_index = {}
    if os.path.isdir(manroot):
        for sec in os.listdir(manroot):
            d = os.path.join(manroot, sec)
            if not os.path.isdir(d):
                continue
            for f in os.listdir(d):
                if not os.path.isfile(os.path.join(d, f)):
                    continue
                m = re.match(r'^(.*?)(\.[0-9][a-z0-9]*)(\.gz)?$', f)
                if not m:
                    continue
                man_index.setdefault(m.group(1).split('.')[0], []).append(os.path.join(d, f))

    comp_root = os.path.join(xdir, 'usr', 'share')
    doc_root = os.path.join(xdir, 'usr', 'share', 'doc')

    progs_dir = os.path.join(snap, 'programs')
    os_dir = os.path.join(snap, 'os')
    os.makedirs(progs_dir, exist_ok=True)
    for sub in ['man', 'info', 'completions', 'docs', 'man-index', 'descriptions', 'package-db', 'licences']:
        os.makedirs(os.path.join(os_dir, sub), exist_ok=True)

    byname = {}
    for path, name, real, ino, size, mode in after:
        byname.setdefault(name, {'paths': [], 'real': real, 'ino': ino, 'size': int(size), 'mode': mode})
        byname[name]['paths'].append(path)

    PATH_DIRS = ('/bin/', '/sbin/', '/usr/bin/', '/usr/sbin/', '/root/.nix-profile/bin/',
                 '/nix/var/nix/profiles/', '/run/current-system/sw/bin/')
    records = []
    for name, info in sorted(byname.items()):
        pdir = os.path.join(progs_dir, name)
        os.makedirs(pdir, exist_ok=True)
        real = info['real']
        if real in sha_map:
            real_size, digest = sha_map[real]
        else:
            real_size = None
            try:
                digest = sha256(real)
            except OSError:
                digest = None
        store_path, store_name, pkg, ver = nix_owner(real)
        if pkg in doc_pkgs:
            origin = 'docs'
        elif pkg in init_pkgs or name in image_names:
            origin = 'image-default'
        else:
            origin = 'frame'
        rec = {
            'name': name, 'paths': info['paths'], 'real_path': real, 'inode': info['ino'],
            'size': info['size'], 'mode': info['mode'], 'real_size': real_size, 'sha256': digest,
            'class': 'system-internal' if any(('/libexec/' in p or p.startswith(('/usr/libexec', '/usr/lib/'))) for p in info['paths']) else 'user-facing',
            'in_path': any(p.startswith(PATH_DIRS) or p.split('/')[1:2] == ['bin'] for p in info['paths']),
            'added_for_docs': origin == 'docs',
            'origin': origin,
            'owner': (pkg + ('-' + ver if ver else '')) if pkg else '',
            'package': pkg, 'version': ver, 'store_path': store_path, 'store_name': store_name,
            'docs': {'man': [], 'completions': [], 'doc_dir': None, 'whatis': None},
            'help': {'forms': 0, 'any_help_like': None},
        }
        for mp in man_index.get(name, []):
            rel = os.path.relpath(mp, manroot)
            dst = os.path.join(pdir, 'man', rel)
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(mp, dst)
            rec['docs']['man'].append(rel)
        hdir = os.path.join(raw, 'help', name)
        if os.path.isdir(hdir):
            hout = os.path.join(pdir, 'help')
            os.makedirs(hout, exist_ok=True)
            for f in sorted(os.listdir(hdir)):
                shutil.copyfile(os.path.join(hdir, f), os.path.join(hout, f))
            rec['help']['forms'] = len([f for f in os.listdir(hdir) if f.endswith('.rc')])
        for cr in ['usr/share/bash-completion/completions', 'usr/share/zsh/site-functions',
                   'usr/share/zsh/functions/Completion', 'usr/share/fish/vendor_completions.d',
                   'usr/share/fish/completions']:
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

    if os.path.isdir(manroot):
        shutil.copytree(manroot, os.path.join(os_dir, 'man'), dirs_exist_ok=True)
    for src, sub in [(os.path.join(xdir, 'usr', 'share', 'info'), 'info'),
                     (os.path.join(xdir, 'usr', 'share', 'doc'), 'docs'),
                     (os.path.join(xdir, 'usr', 'share', 'help'), 'docs')]:
        if os.path.isdir(src):
            shutil.copytree(src, os.path.join(os_dir, sub, os.path.basename(src)), dirs_exist_ok=True)
    for f in ['whatis', 'index.db', 'whatis.db']:
        p = os.path.join(meta, f)
        if os.path.exists(p):
            shutil.copyfile(p, os.path.join(os_dir, 'man-index', f))
    for f in sorted(os.listdir(meta)):
        if f.startswith('nix-') or f in ('pkgmgr', 'uname', 'mandb.log'):
            shutil.copyfile(os.path.join(meta, f), os.path.join(os_dir, 'package-db', f))
    for f in ['descriptions.tsv']:
        p = os.path.join(meta, f)
        if os.path.exists(p):
            shutil.copyfile(p, os.path.join(os_dir, 'descriptions', f))

    def num(p):
        try:
            return int(open(p).read().strip() or 0)
        except Exception:
            return None

    frame_pkgs = sorted(prof_pkgs - doc_pkgs - init_pkgs)
    init_pkgs_list = sorted(init_pkgs)
    summary = {
        'family': fam, 'os_release': osr, 'harvest_started': started, 'harvest_finished': finished,
        'arch': 'aarch64',
        'programs_total': len(records),
        'programs_unique_names': len(byname),
        'programs_added_for_docs': sum(1 for r in records if r['added_for_docs']),
        'programs_system_internal': sum(1 for r in records if r['class'] == 'system-internal'),
        'programs_image_default': sum(1 for r in records if r['origin'] == 'image-default'),
        'programs_frame': sum(1 for r in records if r['origin'] == 'frame'),
        'added_for_docs_set': sorted(r['name'] for r in records if r['added_for_docs']),
        'man_files': sum(len(r['docs']['man']) for r in records),
        'with_man': sum(1 for r in records if r['docs']['man']),
        'with_help_capture': sum(1 for r in records if r['help']['forms']),
        'with_completions': sum(1 for r in records if r['docs']['completions']),
        'nix': {
            'image': 'nixos/nix:latest',
            'route': 'nixos/nix:latest + one nix-env -iA call: frame + systemd suite + nixos-* tools + installer/base profile + filesystem/base system tools (nixos-minimal is the 42-attr frame+docs subset)',
            'profile_realpath': (read_lines(os.path.join(meta, 'nix-profile-realpath.txt')) or [''])[0],
            'channel_version': channel.get('channel_version', ''),
            'channel_revision': channel.get('channel_revision', ''),
            'nix_version': channel.get('nix_version', ''),
            'manifest_style': 'old-style nix-env manifest.nix in the image; nix profile (flakes) not used',
            'store_paths': len(read_lines(os.path.join(meta, 'nix-store-paths.txt'))),
            'store_man_files': num(os.path.join(meta, 'nix-store-man-files.txt')),
            'store_bin_files': num(os.path.join(meta, 'nix-store-bin-files.txt')),
            'profile_packages_after': len(prof_pkgs),
            'profile_packages_initial': init_pkgs_list,
            'doc_packages': sorted(doc_pkgs),
            'added_for_docs_rule': 'owning package in nix-doc-packages.txt (no census diff: frame+docs installed in one nix-env call)',
        },
        'frame': {
            'attrs': read_lines(os.path.join(meta, 'nix-frame-attrs.txt')),
            'system_attrs': read_lines(os.path.join(meta, 'nix-system-attrs.txt')),
            'doc_attrs': read_lines(os.path.join(meta, 'nix-doc-attrs.txt')),
            'matched_with': 'NixOS environment.corePackages + environment.defaultPackages (nixos/modules/config/system-path.nix) + the corePackages that nixos/modules/tasks/network-interfaces.nix adds unconditionally (host hostname iproute2 iputils nettools)',
            'packages_installed_for_frame': frame_pkgs,
            'packages_installed_total': sorted(prof_pkgs),
            'notes': ('nixos/nix:latest is not a NixOS system: no /run/current-system, no /etc/os-release, '
                      'no /usr/bin; programs come from the default profile env (buildEnv symlink farm) and '
                      '/nix/store. Frame + doc packages installed with one nix-env -iA from the image nixpkgs '
                      'channel; man/info/completion trees dereferenced from $PROFILE/share into /usr/share '
                      'by prep-nixos.sh.'),
        },
    }
    with open(os.path.join(snap, '_snapshot.json'), 'w', encoding='utf-8') as f:
        json.dump(summary, f, indent=1)
    print(json.dumps(summary, indent=1)[:4000])

if __name__ == '__main__':
    main()
