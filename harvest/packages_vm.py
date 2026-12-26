#!/usr/bin/env python3
"""2-R62 — assemble a VM package-manager landscape snapshot from the VM captures.

usage: python3 harvest/packages_vm.py <canonical> [<canonical> ...]
  e.g. python3 harvest/packages_vm.py ubuntu-26.04 debian-13 ...

Inputs (all already on disk, no network):
  data/programs/<canonical>-arm64-2026-12-26/   the VM program snapshot (os/etc, os/system/packages,
                                                os/package-db, raw/meta) and the VM pin
  data/packages/<canonical>-arm64-2026-12-26/vmraw/  the in-VM re-extract (harvest/vm/pull_packages.sh:
                                                full installed metadata, tree inventories, managers --help)
  data/vm/prov/<canonical>/out/meta/descriptions.tsv  nixpkgs attr descriptions (nixos only)
Writes:
  data/packages/<canonical>-arm64-2026-12-26/raw/...  (2-R50 raw layout)
  then calls harvest/organize_packages.py for packages.jsonl, managers.json, repo.json, trees.json,
  config.json, _snapshot.json, manifest.json.
"""
from __future__ import annotations

import json
import os
import shutil
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import organize_packages  # noqa: E402

SHORT = {'ubuntu-26.04': 'ubuntu', 'debian-13': 'debian', 'fedora-45': 'fedora', 'arch': 'arch',
         'opensuse-tumbleweed': 'opensuse', 'alpine-3.24': 'alpine', 'gentoo': 'gentoo',
         'nixos-26.11': 'nixos'}

CONFIG_DIRS = ['/etc/apt', '/etc/dpkg', '/etc/dnf', '/etc/yum.repos.d', '/etc/yum.conf',
               '/etc/pacman.conf', '/etc/pacman.d', '/etc/zypp', '/etc/portage', '/etc/nix',
               '/etc/apk', '/etc/rpm', '/etc/dpkg.cfg.d', '/etc/apt.conf.d']

# repository universe: (file in program-snapshot os/system/packages, manager, method, detail files)
REPO_INFO = {
    'ubuntu-26.04': ('apt-pkgnames.txt', 'apt',
                     'apt-cache pkgnames | wc -l (VM repo indices, captured 2026-12-26; no refresh)'),
    'debian-13': ('apt-pkgnames.txt', 'apt',
                  'apt-cache pkgnames | wc -l (VM repo indices, captured 2026-12-26; no refresh)'),
    'fedora-45': ('repo-pkgnames.txt', 'dnf5',
                  'dnf -q repoquery --available --qf %{name} | LC_ALL=C sort -u (VM repo indices)'),
    'opensuse-tumbleweed': ('repo-pkgnames.txt', 'zypper',
                            'zypper --no-refresh -n packages | awk Name | LC_ALL=C sort -u (VM solv cache)'),
    'arch': ('pacman-sync-names.txt', 'pacman',
             'pacman -Slq | LC_ALL=C sort -u (VM pacman sync databases)'),
    'alpine-3.24': ('repo-pkgnames.txt', 'apk',
                    'APKINDEX P: names from /var/cache/apk/*.tar.gz | LC_ALL=C sort -u (fallback apk search -q)'),
    'gentoo': ('repo-pkgnames.txt', 'portage',
               'find /var/db/repos/gentoo -maxdepth 3 -name *.ebuild | <cat>/<pkg> | LC_ALL=C sort -u'),
    'nixos-26.11': ('repo-pkgnames.txt', 'nixpkgs-attrs',
                    'nixpkgs top-level attrNames (builtins.attrNames (import <nixpkgs> {}), nix-instantiate eval)'),
}


def shell_short(canon):
    return SHORT[canon]


def assemble(canon):
    fam = shell_short(canon)
    snap = os.path.join(REPO, 'data', 'packages', '%s-arm64-2026-12-26' % canon)
    prog = os.path.join(REPO, 'data', 'programs', '%s-arm64-2026-12-26' % canon)
    vmraw = os.path.join(snap, 'vmraw')
    ospack = os.path.join(prog, 'os', 'system', 'packages')
    raw = os.path.join(snap, 'raw')
    if os.path.isdir(raw):
        shutil.rmtree(raw)
    for d in ('meta', 'managers', 'config/files', 'trees', 'pkgs/repo'):
        os.makedirs(os.path.join(raw, d), exist_ok=True)

    cap = json.load(open(os.path.join(REPO, 'data', 'vm', 'capture-%s.json' % canon)))
    # ---- meta ----
    for fn, dst in (('os-release', 'os-release'), ('os-release-usrlib', 'os-release-usrlib'),
                    ('uname.txt', 'uname.txt')):
        src = os.path.join(vmraw, 'meta', fn)
        if os.path.isfile(src):
            shutil.copyfile(src, os.path.join(raw, 'meta', dst))
    open(os.path.join(raw, 'meta', 'family.txt'), 'w').write(fam + '\n')
    open(os.path.join(raw, 'meta', 'captured_at.txt'), 'w').write(
        (cap.get('finished') or cap.get('recorded_at') or '') + '\n')
    open(os.path.join(raw, 'meta', 'source.txt'), 'w').write('vm\n')
    open(os.path.join(raw, 'meta', 'vm.txt'), 'w').write('%s\n' % cap.get('vm', 'codex-' + canon))
    open(os.path.join(raw, 'meta', 'program_snapshot.txt'), 'w').write(
        os.path.basename(prog) + '\n')

    # ---- managers (in-VM re-extract: tools.tsv + help + version) ----
    shutil.copyfile(os.path.join(vmraw, 'managers', 'tools.tsv'),
                    os.path.join(raw, 'managers', 'tools.tsv'))
    for sub in ('help', 'version'):
        src = os.path.join(vmraw, 'managers', sub)
        dst = os.path.join(raw, 'managers', sub)
        if os.path.isdir(src):
            shutil.copytree(src, dst, dirs_exist_ok=True)

    # ---- installed package dumps (in-VM re-extract) ----
    for fn in os.listdir(os.path.join(vmraw, 'pkgs')):
        p = os.path.join(vmraw, 'pkgs', fn)
        if os.path.isfile(p):
            shutil.copyfile(p, os.path.join(raw, 'pkgs', fn))
    if fam == 'nixos':
        nd = os.path.join(REPO, 'data', 'vm', 'prov', canon, 'out', 'meta', 'descriptions.tsv')
        if os.path.isfile(nd):
            shutil.copyfile(nd, os.path.join(raw, 'pkgs', 'nix-descriptions.tsv'))

    # ---- repo universe (VM capture lists) ----
    rfile, mgr, method = REPO_INFO[canon]
    rsrc = os.path.join(ospack, rfile)
    names = [l for l in open(rsrc, errors='replace').read().splitlines() if l.strip()]
    universe = len(set(names))
    shutil.copyfile(rsrc, os.path.join(raw, 'pkgs', 'repo', 'repo-names.txt'))
    detail = {'names_file': rfile, 'names_file_bytes': os.path.getsize(rsrc),
              'captured_by': 'data/programs/%s/os/system/packages/%s' % (os.path.basename(prog), rfile)}
    if fam in ('ubuntu', 'debian'):
        detail['stats'] = organize_packages.rd(os.path.join(ospack, 'apt-cache-stats.txt'))[:600]
        detail['sources'] = organize_packages.rd(os.path.join(ospack, 'apt-sources.txt'))[:400]
    elif fam == 'fedora':
        detail['repolist'] = organize_packages.rd(os.path.join(ospack, 'dnf-repolist.txt'))[:600]
        detail['note'] = 'dnf5 queryformat does not interpret \\t/\\n: names only'
    elif fam == 'opensuse':
        detail['repos'] = organize_packages.rd(os.path.join(ospack, 'zypper-repos.txt'))[:600]
    elif fam == 'arch':
        detail['repos'] = organize_packages.rd(os.path.join(ospack, 'pacman-conf.txt'))[:400]
    elif fam == 'alpine':
        detail['policy'] = organize_packages.rd(os.path.join(ospack, 'apk-policy.txt'))[:200]
        detail['repositories'] = organize_packages.rd(os.path.join(ospack, 'apk-repositories.txt'))[:200]
    elif fam == 'gentoo':
        special = organize_packages.rd(os.path.join(vmraw, 'trees', 'db-special.txt'))
        for line in special.splitlines():
            if line.startswith('ebuilds:'):
                detail['ebuilds'] = int(line.split(':', 1)[1].strip())
            if line.startswith('categories:'):
                detail['categories'] = int(line.split(':', 1)[1].strip())
        detail['method_note'] = 'distinct <cat>/<pkg> names in the synced tree; ebuild count in ebuilds'
        bk = os.path.join(ospack, 'binhost-pkgnames.txt')
        if os.path.isfile(bk):
            detail['binhost_names'] = sum(1 for _ in open(bk, errors='replace'))
        if detail.get('ebuilds'):
            # apples-to-apples with 2-R50 (which counted ebuilds: 33,683 in 185 categories)
            detail['distinct_packages'] = universe
            universe = detail['ebuilds']
            method = 'find /var/db/repos/gentoo -name *.ebuild | wc -l (VM synced tree; distinct <cat>/<pkg> in detail)'
    elif fam == 'nixos':
        detail['channels'] = organize_packages.rd(os.path.join(ospack, 'nix-channels.txt'))[:200]
        detail['nixos_version'] = organize_packages.rd(os.path.join(ospack, 'nixos-version.txt'))[:120]
        detail['method_note'] = ('top-level nixpkgs attrNames; 2-R50 counted `nix-env -qaP` '
                                 'attribute paths (105,450) in a container')
    json.dump({'family': fam, 'manager': mgr, 'universe': universe, 'method': method,
               'detail': detail},
              open(os.path.join(raw, 'pkgs', 'repo', 'vm-repo.json'), 'w'), indent=1)

    # ---- config surfaces: the package-manager /etc dirs from the VM /etc capture ----
    tree = os.path.join(prog, 'os', 'etc', 'etc-tree.tsv')
    files_src = os.path.join(prog, 'os', 'etc', 'files')
    rows, dirs = [], []
    lines = organize_packages.rd(tree).splitlines()
    seen_dirs = set()
    for line in lines:
        p = line.split('\t')
        if len(p) < 7:
            continue
        path = p[0]
        hit = None
        for d in CONFIG_DIRS:
            if path == d or path.startswith(d + '/'):
                hit = d
                break
        if not hit:
            continue
        rows.append(line)
        seen_dirs.add(hit)
        if p[1] == 'f' and p[6] == '0' and p[2].isdigit() and int(p[2]) <= 65536:
            src = os.path.join(files_src, path.lstrip('/'))
            if os.path.isfile(src):
                dst = os.path.join(raw, 'config', 'files', path.lstrip('/'))
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.copyfile(src, dst)
    # dirs.txt: a config dir is listed when it exists in the VM /etc capture (file or any entry)
    for d in CONFIG_DIRS:
        if d in seen_dirs or any(r.startswith(d + '\t') for r in lines):
            dirs.append(d)
    with open(os.path.join(raw, 'config', 'config-tree.tsv'), 'w') as f:
        for r in sorted(rows):
            f.write(r + '\n')
    open(os.path.join(raw, 'config', 'dirs.txt'), 'w').write('\n'.join(dirs) + ('\n' if dirs else ''))

    # ---- trees ----
    for fn in os.listdir(os.path.join(vmraw, 'trees')):
        shutil.copyfile(os.path.join(vmraw, 'trees', fn), os.path.join(raw, 'trees', fn))

    # ---- image marker (VM pin) ----
    pin = cap.get('pin') or {}
    open(os.path.join(snap, '_image.txt'), 'w').write(
        '%s sha256:%s (lima vm %s)\n' % (pin.get('image_url', ''), pin.get('sha256', ''),
                                         cap.get('vm', 'codex-' + canon)))

    # ---- organize (2-R50 organizer, VM mode) ----
    old = sys.argv
    sys.argv = ['organize_packages.py', snap]
    try:
        organize_packages.main()
    finally:
        sys.argv = old


def main():
    if len(sys.argv) < 2:
        print(__doc__)
        sys.exit(2)
    for canon in sys.argv[1:]:
        assemble(canon)


if __name__ == '__main__':
    main()
