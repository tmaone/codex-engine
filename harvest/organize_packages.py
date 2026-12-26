#!/usr/bin/env python3
"""2-R50 — organize a package-manager landscape snapshot (raw -> packages.jsonl + summaries).

usage: harvest/organize_packages.py <snapshot-dir>

Writes into the snapshot dir (raw/ stays the capture):
  packages.jsonl   installed-package records (name, version, summary, size, maintainer, homepage …)
  managers.json    manager toolchain + card status (baseline/dev cards) + help/man as shipped
  repo.json        availability-universe counts per manager
  trees.json       data-tree / database inventories (files, dirs, links, bytes, depth, top entries)
  _snapshot.json   summary
  manifest.json    every file: bytes + sha256
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import sys
import time

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CARDS = os.path.join(REPO, 'data', 'cards')
CARDS_DEV = os.path.join(REPO, 'data', 'cards-development')
if os.path.join(REPO, 'harvest') not in sys.path:
    sys.path.insert(0, os.path.join(REPO, 'harvest'))
import snapselect  # noqa: E402


def _snap(store, fam):
    """The family's snapshot dir in a cards store (2-R60: latest date / VM-sourced)."""
    return snapselect.store_snapshot(store, fam)

BASE_SNAP = {
    'macos': 'macos-27.3-arm64-2026-12-23', 'ubuntu': 'ubuntu-26.04-arm64-2026-12-23',
    'debian': 'debian-13-arm64-2026-12-23', 'fedora': 'fedora-45-arm64-2026-12-23',
    'arch': 'arch-arm64-2026-12-23', 'opensuse': 'opensuse-tumbleweed-arm64-2026-12-23',
    'gentoo': 'gentoo-arm64-2026-12-23', 'nixos': 'nixos-system-26.11-arm64-2026-12-23',
    'alpine': 'alpine-3.24-arm64-2026-12-23',
}
DEV_SNAP = {k: v.replace('2026-12-23', '2026-12-25') for k, v in BASE_SNAP.items()}
# 2-R60: the 2-R50 package landscape (data/packages/*-2026-12-25) is still the CONTAINER
# capture; the programme snapshots named in BASE_SNAP/DEV_SNAP are the container-era ones the
# 2-R60 cutover retired, so the card lookups below no longer find them — they now resolve the
# live store snapshots through harvest/snapselect.py (data/cards is VM-sourced since 2-R60).
# The packages landscape itself is queued for a VM re-capture (2-R61): that task replaces
# BASE_SNAP/DEV_SNAP with the VM snapshot names and a new capture date.

# candidate manager toolchain per family (the capture looks for all of them on every family)
CANDIDATES = ['dpkg', 'dpkg-deb', 'dpkg-query', 'dpkg-divert', 'dpkg-split', 'apt', 'apt-get',
              'apt-cache', 'apt-config', 'apt-mark', 'apt-key', 'aptitude', 'rpm', 'rpm2cpio',
              'rpmkeys', 'rpmquery', 'rpmdb', 'dnf', 'dnf5', 'yum', 'repoquery', 'microdnf',
              'pacman', 'pacman-key', 'makepkg', 'repo-add', 'vercmp', 'expac', 'zypper',
              'emerge', 'ebuild', 'equery', 'eselect', 'portageq', 'qlist', 'emerge-webrsync',
              'nix', 'nix-env', 'nix-store', 'nix-build', 'nix-shell', 'nix-collect-garbage',
              'nixos-rebuild', 'nix-channel', 'nix-instantiate', 'nix-prefetch-url', 'apk', 'brew']


def sha256(p):
    h = hashlib.sha256()
    with open(p, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


def rd(p):
    try:
        with open(p, encoding='utf-8', errors='replace') as f:
            return f.read()
    except OSError:
        return ''


def parse_os_release(t):
    d = {}
    for line in t.splitlines():
        if '=' in line and not line.startswith('#'):
            k, v = line.split('=', 1)
            d[k.strip()] = v.strip().strip('"')
    return d


def size_to_bytes(s):
    """pacman 'Installed Size : 485.39 KiB' -> bytes"""
    m = re.match(r'\s*([\d.]+)\s*([KMG]?i?B)?', s or '')
    if not m:
        return None
    v = float(m.group(1))
    u = (m.group(2) or 'B').upper()
    mult = {'B': 1, 'KB': 1000, 'KIB': 1024, 'MB': 1000 ** 2, 'MIB': 1024 ** 2,
            'GB': 1000 ** 3, 'GIB': 1024 ** 3}.get(u, 1)
    return int(v * mult)


# ---- installed-package parsers ------------------------------------------------

def rec(fam, manager, name, version, summary, size, maintainer, homepage, license_=None,
        arch=None, source_db=None, extra=None):
    return {'pkg_id': '%s/%s/%s' % (fam, manager, name), 'family': fam, 'manager': manager,
            'name': name, 'version': version or '', 'summary': (summary or '').strip() or None,
            'size_bytes': size, 'maintainer': (maintainer or '').strip() or None,
            'homepage': (homepage or '').strip() or None, 'license': license_ or None,
            'arch': arch or None, 'source_db': source_db, 'extra': extra or {}}


def parse_deb(raw, fam):
    out = []
    for line in rd(os.path.join(raw, 'pkgs', 'deb.tsv')).splitlines():
        p = line.split('\t')
        if len(p) < 7:
            continue
        name, ver, summ, isz, maint, home, status = p[:7]
        if 'installed' not in status:
            continue
        size = int(isz) * 1024 if isz.strip().isdigit() else None
        out.append(rec(fam, 'dpkg', name, ver, summ, size, maint, home,
                       source_db='/var/lib/dpkg/status', extra={'status': status}))
    return out


def parse_rpm(raw, fam, manager):
    out = []
    for line in rd(os.path.join(raw, 'pkgs', 'rpm.tsv')).splitlines():
        p = line.split('\t')
        if len(p) < 8:
            continue
        name, ver, summ, sz, packager, url, arch, lic = p[:8]
        out.append(rec(fam, manager, name, ver, summ, int(sz) if sz.isdigit() else None,
                       packager, url, lic, arch, source_db='/var/lib/rpm'))
    return out


def parse_pacman(raw, fam):
    out = []
    txt = rd(os.path.join(raw, 'pkgs', 'pacman-qi.txt'))
    cur = {}
    for line in txt.splitlines():
        if not line.strip():
            if cur.get('Name'):
                out.append(_pacman_rec(fam, cur))
            cur = {}
            continue
        if line.startswith('warning:') or ' : ' not in line:
            continue
        k, v = line.split(' : ', 1)
        cur[k.strip()] = v.strip()
    if cur.get('Name'):
        out.append(_pacman_rec(fam, cur))
    return out


def _pacman_rec(fam, d):
    return rec(fam, 'pacman', d.get('Name'), d.get('Version'), d.get('Description'),
               size_to_bytes(d.get('Installed Size')), d.get('Packager'), d.get('URL'),
               d.get('Licenses'), d.get('Architecture'), source_db='/var/lib/pacman/local',
               extra={'install_reason': d.get('Install Reason'),
                      'required_by': d.get('Required By'),
                      'depends': d.get('Depends On')})


def parse_gentoo(raw, fam):
    out = []
    for line in rd(os.path.join(raw, 'pkgs', 'gentoo-vdb.tsv')).splitlines():
        p = line.split('\t')
        if len(p) < 9:
            continue
        cat, pfd, pf, desc, home, lic, size, slot, repo = p[:9]
        pf = pf.strip() or pfd
        m = re.match(r'^(.+?)-(\d[^-]*(?:-r\d+)?)$', pf)
        name, ver = (m.group(1), m.group(2)) if m else (pf, '')
        sz = int(size) if size.strip().isdigit() else None
        out.append(rec(fam, 'portage', name, ver, desc, sz, None, home, lic or None, None,
                       source_db='/var/db/pkg', extra={'category': cat, 'slot': slot.strip(),
                                                       'repository': repo.strip()}))
    return out


def parse_apk(raw, fam):
    out = []
    cur = {}
    for line in rd(os.path.join(raw, 'pkgs', 'apk-installed.txt')).splitlines():
        if not line.strip():
            if cur.get('P'):
                out.append(_apk_rec(fam, cur))
            cur = {}
            continue
        if ':' in line:
            k, v = line.split(':', 1)
            cur[k] = v
    if cur.get('P'):
        out.append(_apk_rec(fam, cur))
    return out


def _apk_rec(fam, d):
    return rec(fam, 'apk', d.get('P'), d.get('V'), d.get('T'),
               int(d['S']) if d.get('S', '').isdigit() else None, d.get('m'), d.get('U'),
               d.get('L'), d.get('A'), source_db='/lib/apk/db/installed',
               extra={'origin': d.get('o'), 'depends': d.get('D'), 'provides': d.get('p')})


def parse_nix(raw, fam):
    """Nix has no per-package description database in the store: names parsed from store paths
    (<32-char hash>-<name>-<version>); the image profile (`nix-env -q`) is the installed set.
    2-R62: optional raw/pkgs/nix-descriptions.tsv (name-version \\t description) joins the
    nixpkgs metadata the VM provisioner evaluated for the frame/doc attrs."""
    out = []
    desc = {}
    for line in rd(os.path.join(raw, 'pkgs', 'nix-descriptions.tsv')).splitlines():
        p = line.split('\t', 1)
        if len(p) == 2 and p[0].strip():
            desc[p[0].strip()] = p[1].strip()
    profile = [l.strip() for l in rd(os.path.join(raw, 'pkgs', 'nix-env-q.txt')).splitlines() if l.strip()]
    seen = {}
    for line in rd(os.path.join(raw, 'pkgs', 'nix-store-list.txt')).splitlines():
        n = line.strip()
        if not n or n.endswith('.drv'):
            continue
        m = re.match(r'^[a-z0-9]{32}-(.+)$', n)
        if not m:
            continue
        rest = m.group(1)
        mv = re.match(r'^(.+?)-(\d[^-]*(?:\.\d+)*[^-]*)$', rest)
        name, ver = (mv.group(1), mv.group(2)) if mv else (rest, '')
        key = (name, ver)
        if key in seen:
            continue
        seen[key] = True
        summary = desc.get('%s-%s' % (name, ver)) or desc.get(name) or None
        out.append(rec(fam, 'nix', name, ver, summary, None, None, None, None, None,
                       source_db='/nix/store', extra={'store_path': n, 'in_profile': name in profile,
                                                      'described': bool(summary)}))
    return out


def parse_brew(raw, fam):
    out = []
    p = os.path.join(raw, 'pkgs', 'brew-info-installed.json')
    if not os.path.isfile(p):
        return out
    d = json.loads(rd(p).split('\nexit=')[0] or '{}')
    for f in d.get('formulae', []):
        out.append(rec(fam, 'brew', f.get('name'), (f.get('versions') or {}).get('stable'),
                       f.get('desc'), None, None, f.get('homepage'), f.get('license'),
                       None, source_db='brew info --json=v2 --installed',
                       extra={'tap': f.get('tap'), 'installed': (f.get('installed') or [{}])[0].get('version'),
                              'deps': len(f.get('dependencies') or []),
                              'caveats': bool(f.get('caveats')),
                              'outdated': f.get('outdated')}))
    for c in d.get('casks', []):
        out.append(rec(fam, 'brew-cask', c.get('token'), c.get('version'), c.get('desc'),
                       None, None, c.get('homepage'), None, None,
                       source_db='brew info --json=v2 --installed',
                       extra={'artifacts': len(c.get('artifacts') or []), 'outdated': c.get('outdated')}))
    return out


def installed(raw, fam):
    out = []
    if os.path.isfile(os.path.join(raw, 'pkgs', 'deb.tsv')):
        out += parse_deb(raw, fam)
    if os.path.isfile(os.path.join(raw, 'pkgs', 'rpm.tsv')):
        out += parse_rpm(raw, fam, 'rpm')
    if os.path.isfile(os.path.join(raw, 'pkgs', 'pacman-qi.txt')):
        out += parse_pacman(raw, fam)
    if os.path.isfile(os.path.join(raw, 'pkgs', 'gentoo-vdb.tsv')):
        out += parse_gentoo(raw, fam)
    if os.path.isfile(os.path.join(raw, 'pkgs', 'apk-installed.txt')):
        out += parse_apk(raw, fam)
    if os.path.isfile(os.path.join(raw, 'pkgs', 'nix-store-list.txt')):
        out += parse_nix(raw, fam)
    if os.path.isfile(os.path.join(raw, 'pkgs', 'brew-info-installed.json')):
        out += parse_brew(raw, fam)
    return out


# ---- managers / cards ---------------------------------------------------------

def card_info(path):
    if not os.path.isfile(path):
        return None
    try:
        c = json.load(open(path))
    except Exception:  # noqa: BLE001
        return {'error': 'unreadable'}
    fdir = os.path.join(os.path.dirname(path), 'fields')

    def flen(name):
        p = os.path.join(fdir, name + '.json')
        if not os.path.isfile(p):
            return None
        try:
            d = json.load(open(p))
        except Exception:  # noqa: BLE001
            return None
        v = d.get('value') if isinstance(d, dict) else d
        return len(v) if isinstance(v, (list, dict)) else None

    return {'options': flen('options'), 'subcommands': flen('subcommands'),
            'env_vars': flen('env_vars'), 'config_files': flen('config_files'),
            'description': bool((c.get('description') or {}).get('value'))}


def clean_ver(ver, vtxt):
    """some tools print a banner/error first (pacman ASCII banner, vercmp/emerge-webrsync have no
    --version, gentoo warns about an unsynced repos.conf): fall back to the captured output."""
    ok = ver and not ver.startswith(('error', 'timeout', '!!!', '--version', 'usage', 'pacman',
                                     'File size', '')) and not ver.startswith('.--.')
    if ok and re.search(r'\d', ver):
        return ver
    m = re.search(r'Pacman v(\d+[\w.\-]*)', vtxt)
    if m:
        return 'Pacman v' + m.group(1)
    m = re.search(r'Portage \d[\w.\-]*', vtxt)
    if m:
        return m.group(0)
    if "Invalid option '--version'" in vtxt or ver.startswith(('error', 'timeout')):
        return 'unknown (no --version)'
    return ver or 'unknown'


DOCS = os.path.join(REPO, 'data', 'docs')


def docs_in_store(fam, tool):
    """True when data/docs/<family>/<section>/<tool>.json (a manager doc record) exists (2-R62)."""
    d = os.path.join(DOCS, fam)
    if not os.path.isdir(d):
        return False
    try:
        for sec in os.listdir(d):
            if os.path.isfile(os.path.join(d, sec, tool + '.json')):
                return True
    except OSError:
        return False
    return False


def managers(raw, fam):
    present = []
    for line in rd(os.path.join(raw, 'managers', 'tools.tsv')).splitlines():
        p = line.split('\t')
        if len(p) < 3:
            continue
        tool, path, ver = p[0], p[1], p[2]
        mans = p[3] if len(p) > 3 else 'none'
        hb = int(p[4]) if len(p) > 4 and p[4].isdigit() else None
        docs = p[5] if len(p) > 5 else 'none'
        helpf = os.path.join(raw, 'managers', 'help', '%s.help.txt' % tool)
        htrunc = os.path.isfile(helpf) and os.path.getsize(helpf) >= 262144
        vtxt = rd(os.path.join(raw, 'managers', 'version', '%s.version.txt' % tool))
        ver = clean_ver(ver, vtxt)
        # 2-R60: the card lookups follow the live stores (VM-sourced since the cutover); the
        # BASE_SNAP/DEV_SNAP container-era dirs no longer exist.
        _c = _snap(CARDS, fam)
        _d = _snap(CARDS_DEV, fam)
        base = card_info(os.path.join(CARDS, _c, tool, 'card.json')) if _c else None
        dev = card_info(os.path.join(CARDS_DEV, _d, tool, 'card.json')) if _d else None
        present.append({'tool': tool, 'path': path, 'version': ver,
                        'man_pages_as_shipped': mans, 'doc_dirs': docs,
                        'help_captured': True, 'help_bytes': hb, 'help_truncated': bool(htrunc),
                        'card_baseline': base, 'card_dev': dev,
                        'docs_in_store': docs_in_store(fam, tool)})
    names = [m['tool'] for m in present]
    return {'family': fam, 'present': present, 'present_names': names,
            'absent_candidates': [t for t in CANDIDATES if t not in names]}


# ---- repo universe ------------------------------------------------------------

def repo(raw, fam):
    rdir = os.path.join(raw, 'pkgs', 'repo')
    out = {'family': fam, 'manager': None, 'universe': None, 'method': None, 'detail': {}}
    files = os.listdir(rdir) if os.path.isdir(rdir) else []

    # 2-R62 VM-sourced: the VM package sweep already captured the repository name universe
    # (os/system/packages/*-pkgnames.txt) — the host assembler writes vm-repo.json with the
    # manager, count, method and detail, plus the name list as repo-names.txt.
    if 'vm-repo.json' in files:
        try:
            vm = json.load(open(os.path.join(rdir, 'vm-repo.json')))
            out.update(manager=vm.get('manager'), universe=vm.get('universe'),
                       method=vm.get('method'), detail=vm.get('detail') or {})
        except Exception:  # noqa: BLE001
            pass
        return out

    def cnt(name):
        t = rd(os.path.join(rdir, name)).strip().split('\n')[0].strip()
        return int(t) if t.isdigit() else None

    if 'apt-count.txt' in files:
        n = cnt('apt-count.txt')
        upd = rd(os.path.join(rdir, 'apt-update.log'))
        out.update(manager='apt', universe=n, method='apt-get update -qq; apt-cache pkgnames | wc -l',
                   detail={'update_rc': 'ok' if 'exit=0' in upd else upd.strip()[-120:],
                           'names_file_bytes': os.path.getsize(os.path.join(rdir, 'apt-pkgnames.txt')),
                           'stats': rd(os.path.join(rdir, 'apt-cache-stats.txt'))[:600]})
    elif 'dnf-count.txt' in files:
        n = cnt('dnf-count.txt')
        out.update(manager='dnf5', universe=n,
                   method='dnf -q makecache; dnf -q repoquery --available | wc -l',
                   detail={'repolist': rd(os.path.join(rdir, 'dnf-repolist.txt'))[:600],
                           'note': 'dnf5 queryformat does not interpret \\t/\\n: counts only, no summaries'})
    elif 'zypper-count.txt' in files:
        n = cnt('zypper-count.txt')
        out.update(manager='zypper', universe=(n - 4 if n else n),
                   method='zypper refresh; zypper pa | wc -l (minus 4 header lines)',
                   detail={'raw_lines': n, 'repos': rd(os.path.join(rdir, 'zypper-repos.txt'))[:600]})
    elif 'pacman-count.txt' in files:
        n = cnt('pacman-count.txt')
        out.update(manager='pacman', universe=n, method='pacman -Sy --disable-sandbox; pacman -Slq | wc -l',
                   detail={'repos': rd(os.path.join(rdir, 'pacman-repos.txt'))[:300]})
    elif 'apk-count.txt' in files:
        n = cnt('apk-count.txt')
        out.update(manager='apk', universe=n, method='apk update; apk search -v | wc -l',
                   detail={'search_file_bytes': os.path.getsize(os.path.join(rdir, 'apk-search.txt'))})
    # optional universe attempts (gentoo tree / nixpkgs channel)
    if 'gentoo-tree.txt' in files:
        t = rd(os.path.join(rdir, 'gentoo-tree.txt'))
        m = re.search(r'ebuilds:\s*(\d+)', t)
        out.update(manager='portage', universe=int(m.group(1)) if m else None,
                   method='emerge-webrsync then find /var/db/repos/gentoo -name "*.ebuild" | wc -l',
                   detail={'tree_txt': t.strip()[:400]})
    if 'nix-nixpkgs-qa.rc' in files:
        rc = rd(os.path.join(rdir, 'nix-nixpkgs-qa.rc')).split()
        out.update(manager='nixpkgs-channel', universe=int(rc[1]) if len(rc) > 1 and rc[1].isdigit() else None,
                   method='nix-channel nixpkgs-unstable; nix-env -qaP | wc -l',
                   detail={'rc': rc, 'err_head': rd(os.path.join(rdir, 'nix-nixpkgs-qa.err'))[:400]})
    if fam == 'macos':
        api = os.path.join(raw, 'api')
        det = {}
        for fn, kind in (('formula.json', 'formulae'), ('cask.json', 'casks')):
            p = os.path.join(api, fn)
            if not os.path.isfile(p):
                continue
            d = json.load(open(p))
            key = 'name' if kind == 'formulae' else 'token'
            desc = sum(1 for x in d if x.get('desc'))
            det[kind] = {'count': len(d), 'with_desc': desc,
                         'desc_pct': round(100.0 * desc / max(1, len(d)), 1),
                         'bytes': os.path.getsize(p)}
        out.update(manager='brew', universe=(det.get('formulae', {}).get('count', 0) +
                                              det.get('casks', {}).get('count', 0)),
                   method='Homebrew formula.json + cask.json (formulae.brew.sh API, cached 2-R46)',
                   detail=det)
    return out


# ---- config & trees -----------------------------------------------------------

def _rows(path):
    """TSV lines; a 'name'/'path' header line (macOS capture) or none (container capture)."""
    lines = rd(path).splitlines()
    if lines and lines[0].split('\t')[0] in ('name', 'path'):
        lines = lines[1:]
    return lines


def conf(raw, fam):
    rows = []
    for line in _rows(os.path.join(raw, 'config', 'config-tree.tsv')):
        p = line.split('\t')
        if len(p) < 6:
            continue
        t = p[1]
        if t == 'f':
            t = 'file'
        elif t == 'l':
            t = 'symlink'
        # capture columns: path type size mtime mode sha256 restricted link-target
        # (2-R50's organizer read p[3] (mtime) as the hash; fixed 2-R62 — real sha256 at p[5])
        rows.append({'path': p[0], 'type': t,
                     'size': int(p[2]) if p[2].isdigit() else 0,
                     'sha256': p[5] if len(p) > 5 and p[5] not in ('-', '') else None,
                     'restricted': (p[6] == '1') if len(p) > 6 else False,
                     'link_target': p[7] if len(p) > 7 and p[7] else None})
    files = [r for r in rows if r['type'] == 'file']
    return {'family': fam, 'entries': len(rows), 'files': len(files), 'bytes': sum(r['size'] for r in files),
            'restricted': sum(1 for r in rows if r['restricted']), 'content_hashes': sum(1 for r in files if r['sha256']),
            'entries_list': rows}


def trees(raw, fam):
    rows = []
    for line in _rows(os.path.join(raw, 'trees', 'trees.tsv')):
        p = line.split('\t')
        if len(p) < 8:
            continue
        rows.append({'name': p[0], 'path': p[1], 'exists': p[2] == '1',
                     'files': int(p[3] or 0), 'dirs': int(p[4] or 0), 'symlinks': int(p[5] or 0),
                     'bytes': int(p[6] or 0), 'depth': int(p[7] or 0),
                     'capped': (p[8] == '1') if len(p) > 8 else False,
                     'top': (p[9] if len(p) > 9 else '').split(',')[:6],
                     'du_bytes': int(p[10]) if len(p) > 10 and p[10].isdigit() else None})
    return {'family': fam, 'trees': rows}


def main():
    snap = os.path.abspath(sys.argv[1].rstrip('/'))
    raw = os.path.join(snap, 'raw')
    fam = rd(os.path.join(raw, 'meta', 'family.txt')).strip() or 'unknown'
    osr = parse_os_release(rd(os.path.join(raw, 'meta', 'os-release')))
    if fam == 'macos' and 'ProductName' in rd(os.path.join(raw, 'meta', 'os-release')):
        osr = {'PRETTY_NAME': 'macOS ' + rd(os.path.join(raw, 'meta', 'os-release')).split('ProductVersion:')[-1].split('\n')[0].strip(),
               'ID': 'macos'}
    if not osr:
        osr = {'PRETTY_NAME': 'unknown (no /etc/os-release in the image)', 'ID': fam}
    pkgs = installed(raw, fam)
    with open(os.path.join(snap, 'packages.jsonl'), 'w', encoding='utf-8') as f:
        for r in pkgs:
            f.write(json.dumps(r, ensure_ascii=False) + '\n')
    mg = managers(raw, fam)
    json.dump(mg, open(os.path.join(snap, 'managers.json'), 'w'), indent=1)
    rp = repo(raw, fam)
    json.dump(rp, open(os.path.join(snap, 'repo.json'), 'w'), indent=1)
    tr = trees(raw, fam)
    json.dump(tr, open(os.path.join(snap, 'trees.json'), 'w'), indent=1)
    cf = conf(raw, fam)
    json.dump(cf, open(os.path.join(snap, 'config.json'), 'w'), indent=1)

    with_summary = sum(1 for r in pkgs if r['summary'])
    by_mgr = {}
    for r in pkgs:
        by_mgr[r['manager']] = by_mgr.get(r['manager'], 0) + 1
    summary = {
        'protocol': '25 §3 (system configuration landscape) / 22 §6 layout — package-manager layer',
        'round': ('2-R62 (package-manager landscape, VM)' if rd(os.path.join(raw, 'meta', 'source.txt')).strip() == 'vm'
                  else '2-R50 (package-manager landscape)'),
        'snapshot': os.path.basename(snap),
        'family': fam,
        'os_release': osr,
        'image': rd(os.path.join(snap, '_image.txt')).strip(),
        'captured_at': rd(os.path.join(raw, 'meta', 'captured_at.txt')).strip(),
        'organized_at': time.strftime('%Y-%m-%dT%H:%M:%SZ', time.gmtime()),
        'managers': {'present': mg['present_names'], 'count': len(mg['present_names']),
                     'carded_baseline': [m['tool'] for m in mg['present'] if m['card_baseline']],
                     'carded_dev': [m['tool'] for m in mg['present'] if m['card_dev']],
                     'docs_in_store': [m['tool'] for m in mg['present'] if m.get('docs_in_store')],
                     'uncarded': [m['tool'] for m in mg['present']
                                  if not m['card_baseline'] and not m['card_dev']]},
        'installed': {'total': len(pkgs), 'by_manager': by_mgr, 'with_summary': with_summary,
                      'desc_pct': round(100.0 * with_summary / max(1, len(pkgs)), 1),
                      'with_size': sum(1 for r in pkgs if r['size_bytes'] is not None),
                      'bytes_installed': sum(r['size_bytes'] or 0 for r in pkgs)},
        'repo': {k: rp.get(k) for k in ('manager', 'universe', 'method')},
        'config': {k: cf.get(k) for k in ('entries', 'files', 'bytes', 'restricted')},
        'trees': {t['name']: {'files': t['files'], 'bytes': t['bytes']}
                  for t in tr['trees'] if t['exists']},
    }
    src = rd(os.path.join(raw, 'meta', 'source.txt')).strip()
    if src:
        summary['source'] = src
        summary['vm'] = rd(os.path.join(raw, 'meta', 'vm.txt')).strip() or None
        summary['program_snapshot'] = rd(os.path.join(raw, 'meta', 'program_snapshot.txt')).strip() or None
    json.dump(summary, open(os.path.join(snap, '_snapshot.json'), 'w'), indent=1)

    files = []
    for root, _dirs, fnames in os.walk(snap):
        for fn in sorted(fnames):
            p = os.path.join(root, fn)
            rel = os.path.relpath(p, snap)
            if rel == 'manifest.json' or rel.startswith('pkglog/'):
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
    print(json.dumps({'family': fam, 'installed': len(pkgs), 'desc_pct': summary['installed']['desc_pct'],
                      'managers': len(mg['present_names']), 'repo': rp.get('universe'),
                      'manifest_files': len(files)}, indent=1))


if __name__ == '__main__':
    main()
