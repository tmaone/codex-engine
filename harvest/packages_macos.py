#!/usr/bin/env python3
"""2-R50 — macOS host capture of the package-manager (Homebrew) landscape.

usage: harvest/packages_macos.py <snapshot-dir>

Writes the same raw layout `packages_in_container.sh` produces, for the host:
  meta/       family, uname, sw_vers, tools.tsv (brew present/absent), captured_at.txt
  managers/   tools.tsv (brew), help/ (brew --help, help <sub>, commands), version/
  config/     config-tree.tsv (names only for /opt/homebrew/etc and ~/.config) + brew config/env
  trees/      trees.tsv (Homebrew trees: prefix, Cellar, Caskroom, var, etc, caches, man, completions)
  pkgs/       brew list --formula/--cask, brew info --json=v2 --installed, versions
Read-only; no sudo; no mutating command. Output capped (256 KiB per text capture; JSON has its own cap).
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import time

CAP = 262144
BREW = shutil.which('brew') or '/opt/homebrew/bin/brew'
PREFIX = '/opt/homebrew'
HOME = os.path.expanduser('~')
SUBS = ['formula', 'cask', 'services', 'bundle', 'doctor', 'config', 'env', 'info', 'list',
        'install', 'uninstall', 'update', 'search', 'tap', 'link', 'unlink', 'cleanup', 'deps']


def run(cmd, out, cap=CAP, timeout=180):
    """run a command into a file; JSON captures get no exit= suffix (it breaks the parse)."""
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=timeout)
        data = (p.stdout or b'')[:cap]
        with open(out, 'wb') as f:
            f.write(data)
            if not out.endswith('.json'):
                if p.returncode != 0:
                    f.write(b'\n[stderr] ' + (p.stderr or b'')[:4096] + b'\n')
                f.write(b'\nexit=%d\n' % p.returncode)
        return p.returncode
    except Exception as e:  # noqa: BLE001
        with open(out, 'w') as f:
            f.write('error: %s\n' % e)
        return -1


def walk_tree(path, cap_files=1500000):
    n = {'files': 0, 'dirs': 0, 'links': 0, 'bytes': 0, 'depth': 0}
    if not os.path.exists(path) and not os.path.islink(path):
        return None
    if os.path.islink(path) or os.path.isfile(path):
        sz = os.path.getsize(path) if os.path.isfile(path) else 0
        return {'files': 1, 'dirs': 0, 'links': 1 if os.path.islink(path) else 0,
                'bytes': sz, 'depth': 0}
    base = path.rstrip('/').count('/')
    for root, dirs, files in os.walk(path, followlinks=False):
        if n['files'] > cap_files:
            break
        d = root.count('/') - base
        n['depth'] = max(n['depth'], d)
        n['dirs'] += len(dirs)
        for fn in files:
            p = os.path.join(root, fn)
            n['files'] += 1
            if os.path.islink(p):
                n['links'] += 1
            else:
                try:
                    n['bytes'] += os.path.getsize(p)
                except OSError:
                    pass
    return n


def main():
    snap = os.path.abspath(sys.argv[1])
    out = os.path.join(snap, 'raw')
    for sub in ('meta', 'managers/help', 'managers/version', 'config', 'trees', 'pkgs'):
        os.makedirs(os.path.join(out, sub), exist_ok=True)

    # ---- meta
    open(os.path.join(out, 'meta', 'family.txt'), 'w').write('macos\n')
    open(os.path.join(out, 'meta', 'captured_at.txt'), 'w').write(time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()) + '\n')
    run(['uname', '-a'], os.path.join(out, 'meta', 'uname.txt'))
    run(['sw_vers'], os.path.join(out, 'meta', 'os-release'))
    run([BREW, '--version'], os.path.join(out, 'managers', 'version', 'brew.version.txt'))
    lines = []
    tools = ['brew', 'dpkg', 'rpm', 'apt', 'dnf', 'pacman', 'zypper', 'emerge', 'nix', 'apk',
             'pkgutil', 'installer', 'softwareupdate', 'mas', 'port', 'fink', 'nix-env']
    for t in tools:
        p = shutil.which(t) or (os.path.join(PREFIX, 'bin', t) if os.path.exists(os.path.join(PREFIX, 'bin', t)) else None)
        lines.append('%s\t%s\t%s' % (t, 'present' if p else 'absent', p or ''))
    open(os.path.join(out, 'meta', 'tools.txt'), 'w').write('\n'.join(lines) + '\n')

    # ---- brew as a program: help / subcommand help / commands / completions
    run([BREW, '--help'], os.path.join(out, 'managers', 'help', 'brew.help.txt'))
    run([BREW, 'help'], os.path.join(out, 'managers', 'help', 'brew.help-cmd.txt'))
    run([BREW, 'commands'], os.path.join(out, 'managers', 'help', 'brew-commands.txt'))
    run([BREW, '--env'], os.path.join(out, 'config', 'brew--env.txt'))
    run([BREW, 'config'], os.path.join(out, 'config', 'brew-config.txt'))
    run([BREW, 'env'], os.path.join(out, 'managers', 'help', 'brew-env-cmd.txt'))
    for s in SUBS:
        run([BREW, 'help', s], os.path.join(out, 'managers', 'help', 'brew-help-%s.txt' % s))
    # man pages: inventory of the whole /opt/homebrew/share/man, copy the brew ones
    manroot = os.path.join(PREFIX, 'share', 'man')
    manrows = []
    for root, _dirs, files in os.walk(manroot):
        for fn in sorted(files):
            p = os.path.join(root, fn)
            rel = os.path.relpath(p, manroot)
            try:
                sz = os.path.getsize(p)
            except OSError:
                sz = 0
            manrows.append('%s\t%d' % (rel, sz))
            if rel.startswith('man1/brew') or '/brew.' in rel:
                dst = os.path.join(out, 'managers', 'man', rel)
                os.makedirs(os.path.dirname(dst), exist_ok=True)
                shutil.copyfile(p, dst)
    manrows.sort()
    open(os.path.join(out, 'managers', 'man-pages.tsv'), 'w').write('\n'.join(manrows) + '\n')
    # completions
    comps = []
    for p in [os.path.join(PREFIX, 'share/zsh/site-functions/_brew'),
              os.path.join(PREFIX, 'etc/bash_completion.d/brew'),
              os.path.join(PREFIX, 'share/fish/vendor_completions.d/brew.fish')]:
        if os.path.isfile(p):
            comps.append(p)
            dst = os.path.join(out, 'managers', 'completions', os.path.basename(p))
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            shutil.copyfile(p, dst)
    open(os.path.join(out, 'managers', 'completions.txt'), 'w').write('\n'.join(comps) + '\n')
    man_brew = [r for r in manrows if r.startswith('man1/brew')]
    open(os.path.join(out, 'managers', 'tools.tsv'), 'w').write(
        'brew\t%s\t%s\t%s\t%s\t%s\n' % (
            BREW,
            (subprocess.run([BREW, '--version'], capture_output=True, text=True).stdout.strip().splitlines() or [''])[0],
            ', '.join(os.path.basename(r.split('\t')[0]) for r in man_brew[:6]) or 'none',
            os.path.getsize(os.path.join(out, 'managers', 'help', 'brew.help.txt')),
            'share/man files=%d' % len(manrows)))

    # ---- config surfaces: /opt/homebrew/etc, ~/.config, brewfiles — names only (+hash for the etc files)
    rows = ['path\ttype\tsize\tsha256\tmode\tnames_only']
    for d in [os.path.join(PREFIX, 'etc'), os.path.join(HOME, '.config'), os.path.join(HOME, '.homebrew')]:
        if not os.path.isdir(d):
            continue
        rows.append('%s\tdirectory\t0\t-\t-\t1' % d)
        for name in sorted(os.listdir(d)):
            p = os.path.join(d, name)
            try:
                st = os.lstat(p)
            except OSError:
                continue
            typ = 'symlink->' + os.readlink(p) if os.path.islink(p) else ('directory' if os.path.isdir(p) else 'file')
            rows.append('%s\t%s\t%d\t-\t%o\t1' % (p, typ, st.st_size, st.st_mode & 0o777))
    for f in [os.path.join(HOME, '.brewfile'), os.path.join(HOME, 'Brewfile'), os.path.join(HOME, '.Brewfile')]:
        rows.append('%s\t%s\t0\t-\t-\t1' % (f, 'present' if os.path.exists(f) else 'absent'))
    open(os.path.join(out, 'config', 'config-tree.tsv'), 'w').write('\n'.join(rows) + '\n')

    # ---- trees
    trows = ['name\tpath\texists\tfiles\tdirs\tsymlinks\tbytes\tmax_depth\tcapped\ttop_entries']
    trees = [('homebrew-prefix', PREFIX), ('homebrew-cellar', PREFIX + '/Cellar'),
             ('homebrew-caskroom', PREFIX + '/Caskroom'), ('homebrew-etc', PREFIX + '/etc'),
             ('homebrew-var', PREFIX + '/var'), ('homebrew-share-man', PREFIX + '/share/man'),
             ('homebrew-zsh-functions', PREFIX + '/share/zsh/site-functions'),
             ('homebrew-cache', os.path.join(HOME, 'Library/Caches/Homebrew')),
             ('homebrew-cache-api', os.path.join(HOME, 'Library/Caches/Homebrew/api')),
             ('homebrew-cache-downloads', os.path.join(HOME, 'Library/Caches/Homebrew/downloads'))]
    for name, path in trees:
        st = walk_tree(path)
        if st is None:
            trows.append('%s\t%s\t0\t0\t0\t0\t0\t0\t0\t' % (name, path))
            continue
        top = ','.join(sorted(os.listdir(path))[:6]) if os.path.isdir(path) else ''
        try:
            du = int(subprocess.run(['du', '-sk', path], capture_output=True, text=True,
                                    timeout=600).stdout.split()[0]) * 1024
        except Exception:  # noqa: BLE001
            du = 0
        trows.append('%s\t%s\t1\t%d\t%d\t%d\t%d\t%d\t0\t%s\t%d' % (
            name, path, st['files'], st['dirs'], st['links'], st['bytes'], st['depth'], top, du))
        if os.path.isdir(path):
            lines = ['== %s %s (top-level)' % (name, path)]
            for n in sorted(os.listdir(path))[:20]:
                lines.append(n)
            open(os.path.join(out, 'trees', 'sample-%s.txt' % name), 'w').write('\n'.join(lines) + '\n')
    open(os.path.join(out, 'trees', 'trees.tsv'), 'w').write('\n'.join(trows) + '\n')

    # ---- installed metadata
    run([BREW, 'list', '--formula'], os.path.join(out, 'pkgs', 'brew-list-formula.txt'))
    run([BREW, 'list', '--cask'], os.path.join(out, 'pkgs', 'brew-list-cask.txt'))
    run([BREW, 'list', '--versions'], os.path.join(out, 'pkgs', 'brew-list-versions.txt'))
    run([BREW, 'info', '--json=v2', '--installed'], os.path.join(out, 'pkgs', 'brew-info-installed.json'), cap=64 << 20)
    run([BREW, 'outdated', '--json=v2'], os.path.join(out, 'pkgs', 'brew-outdated.json'), cap=8 << 20)
    run([BREW, 'list', '--formula', '--versions'], os.path.join(out, 'pkgs', 'brew-list-formula-versions.txt'))
    # repo universe is the cached API catalogue (2-R46): copy the two JSONs into raw/api/
    for fn in ('formula.json', 'cask.json'):
        src = os.path.join(HOME, '.hermes/cache/scratch', fn)
        if os.path.isfile(src):
            os.makedirs(os.path.join(out, 'api'), exist_ok=True)
            shutil.copyfile(src, os.path.join(out, 'api', fn))
    open(os.path.join(out, 'meta', 'finished'), 'w').write('done\n')
    print(json.dumps({'snapshot': snap, 'brew': BREW, 'man_pages': len(manrows),
                      'completions': comps}, indent=1))


if __name__ == '__main__':
    main()
