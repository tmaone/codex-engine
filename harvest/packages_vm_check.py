#!/usr/bin/env python3
"""2-R62 — verify the VM package-manager landscape snapshots and compare with 2-R50 (container).

usage: python3 harvest/packages_vm_check.py [--write]
Reads data/packages/<canonical>-arm64-2026-12-26 for the 8 VM families + the macOS host snapshot
and the 2-R50 container snapshots (2026-12-25) if still present; prints the comparison table and
writes docs/2-research/data/program-surface/PKG-verify-2R62.json.
"""
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PKG = os.path.join(REPO, 'data', 'packages')
OUT = os.path.join(REPO, 'docs', '2-research', 'data', 'program-surface', 'PKG-verify-2R62.json')
FAMS = [('ubuntu', 'ubuntu-26.04'), ('debian', 'debian-13'), ('fedora', 'fedora-45'),
        ('arch', 'arch'), ('opensuse', 'opensuse-tumbleweed'), ('alpine', 'alpine-3.24'),
        ('gentoo', 'gentoo'), ('nixos', 'nixos-26.11'), ('macos', 'macos-27.3')]
NEW_DATE = {'macos': '2026-12-25'}
OLD_SNAP = {'macos': 'macos-27.3-arm64-2026-12-25',
            'nixos': 'nixos-system-26.11-arm64-2026-12-25', 'arch': 'arch-arm64-2026-12-25'}


def load(sdir):
    if not os.path.isfile(os.path.join(sdir, '_snapshot.json')):
        return None
    s = json.load(open(os.path.join(sdir, '_snapshot.json')))
    mg = json.load(open(os.path.join(sdir, 'managers.json')))
    rp = json.load(open(os.path.join(sdir, 'repo.json')))
    tr = json.load(open(os.path.join(sdir, 'trees.json')))
    cf = json.load(open(os.path.join(sdir, 'config.json')))
    man = json.load(open(os.path.join(sdir, 'manifest.json')))
    return {'s': s, 'mg': mg, 'rp': rp, 'tr': tr, 'cf': cf, 'man': man}


def row(fam, nl):
    s, mg, rp, cf = nl['s'], nl['mg'], nl['rp'], nl['cf']
    pkgs = [json.loads(l) for l in open(os.path.join(
        PKG, s['snapshot'], 'packages.jsonl')) if l.strip()]
    errs = []
    tools = mg['present']
    if not tools:
        errs.append('no managers')
    for t in tools:
        if not t.get('help_captured'):
            errs.append('no help %s' % t['tool'])
    if not rp.get('universe'):
        errs.append('no repo universe')
    if not pkgs:
        errs.append('no installed packages')
    if len(pkgs) != s['installed']['total']:
        errs.append('installed total mismatch')
    if cf['entries'] != len(cf['entries_list']):
        errs.append('config entries mismatch')
    if nl['man'].get('files', 0) == 0:
        errs.append('empty manifest')
    return {
        'family': fam, 'snapshot': s['snapshot'], 'round': s.get('round'), 'source': s.get('source'),
        'managers': len(tools), 'managers_present': mg['present_names'],
        'carded_baseline': s['managers']['carded_baseline'],
        'carded_dev': s['managers']['carded_dev'],
        'uncarded': s['managers']['uncarded'],
        'docs_in_store': s['managers'].get('docs_in_store', []),
        'man_with_manpage': [t['tool'] for t in tools
                             if t['man_pages_as_shipped'] not in ('none', '', None)],
        'help_captured': sum(1 for t in tools if t.get('help_captured')),
        'config_entries': cf['entries'], 'config_files': cf['files'],
        'config_bytes': cf['bytes'], 'config_restricted': cf['restricted'],
        'installed': len(pkgs), 'with_summary': sum(1 for r in pkgs if r['summary']),
        'desc_pct': s['installed']['desc_pct'],
        'with_size': sum(1 for r in pkgs if r['size_bytes'] is not None),
        'with_homepage': sum(1 for r in pkgs if r['homepage']),
        'with_maintainer': sum(1 for r in pkgs if r['maintainer']),
        'bytes_installed': sum(r['size_bytes'] or 0 for r in pkgs),
        'repo_manager': rp.get('manager'), 'repo_universe': rp.get('universe'),
        'repo_method': rp.get('method'),
        'trees_existing': {t['name']: {'files': t['files'], 'bytes': t['bytes']}
                           for t in nl['tr']['trees'] if t['exists']},
        'manifest_files': nl['man'].get('files'), 'manifest_bytes': nl['man'].get('bytes'),
        'errors': errs,
    }


def r50_universe(fam, olddir):
    """Distinct package names in the 2-R50 raw listing (like-for-like comparison with the VM)."""
    import re
    rdir = os.path.join(olddir, 'raw', 'pkgs', 'repo')
    def rd(p):
        try:
            return open(p, errors='replace').read()
        except OSError:
            return ''
    if fam in ('ubuntu', 'debian'):
        f = os.path.join(rdir, 'apt-pkgnames.txt')
        s = set(l.strip() for l in rd(f).splitlines() if l.strip())
        return {'names': len(s), 'list': s, 'method': 'apt-cache pkgnames (unique names)'}
    if fam == 'fedora':
        s = set()
        for l in rd(os.path.join(rdir, 'dnf-repoquery.txt')).splitlines():
            l = l.strip()
            if not l:
                continue
            m = re.match(r'^(.+?)-\d+:', l.rsplit('.', 1)[0])
            if m:
                s.add(m.group(1))
        return {'names': len(s), 'list': s, 'method': 'dnf repoquery --available NEVRA lines -> distinct name'}
    if fam == 'opensuse':
        s = set()
        for l in rd(os.path.join(rdir, 'zypper-pa.txt')).splitlines():
            p = l.split('|')
            if len(p) >= 5:
                nm = p[2].strip()
                if nm and nm != 'Name' and not set(nm) <= set('- '):
                    s.add(nm)
        return {'names': len(s), 'list': s, 'method': 'zypper pa rows -> distinct name'}
    if fam == 'arch':
        s = set()
        for l in rd(os.path.join(rdir, 'pacman-sl.txt')).splitlines():
            p = l.split()
            if len(p) >= 3:
                s.add(p[1])
        return {'names': len(s), 'list': s, 'method': 'pacman -Sl -> distinct name'}
    if fam == 'alpine':
        lines = [l.strip() for l in rd(os.path.join(rdir, 'apk-search.txt')).splitlines() if l.strip()]
        return {'names': len(lines), 'list': None, 'method': 'apk search -v lines'}
    if fam == 'gentoo':
        m = re.search(r'ebuilds:\s*(\d+)', rd(os.path.join(rdir, 'gentoo-tree.txt')))
        return {'names': int(m.group(1)) if m else None, 'list': None, 'method': 'find ebuilds'}
    if fam == 'nixos':
        rc = rd(os.path.join(rdir, 'nix-nixpkgs-qa.rc')).split()
        return {'names': int(rc[1]) if len(rc) > 1 and rc[1].isdigit() else None,
                'list': None, 'method': 'nix-env -qaP attribute paths'}
    return {'names': None, 'list': None, 'method': None}


def main():
    rows, total_err = [], 0
    for fam, canon in FAMS:
        date = NEW_DATE.get(fam, '2026-12-26')
        new = load(os.path.join(PKG, '%s-arm64-%s' % (canon, date)))
        olddir = os.path.join(PKG, OLD_SNAP.get(fam, '%s-arm64-2026-12-25' % canon))
        old = load(olddir)
        if not new:
            print('MISSING', fam)
            total_err += 1
            continue
        r = row(fam, new)
        if old:
            os_ = old['s']
            old_pkgs = [json.loads(l) for l in open(os.path.join(
                PKG, os_['snapshot'], 'packages.jsonl')) if l.strip()]
            r['r50'] = {'snapshot': os_['snapshot'], 'source': os_.get('source', 'container'),
                        'managers': old['s']['managers']['count'],
                        'config_entries': old['cf']['entries'],
                        'installed': len(old_pkgs),
                        'desc_pct': os_['installed']['desc_pct'],
                        'repo_universe': old['rp'].get('universe'),
                        'repo_method': old['rp'].get('method')}
            try:
                ru = r50_universe(fam, olddir)
                r['r50']['unique'] = ru['names']
                r['r50']['unique_method'] = ru['method']
                newnames_path = os.path.join(PKG, new['s']['snapshot'], 'raw', 'pkgs', 'repo', 'repo-names.txt')
                if ru['list'] is not None and os.path.isfile(newnames_path):
                    vmn = set(l.strip() for l in open(newnames_path, errors='replace').read().splitlines() if l.strip())
                    r['r50']['same_names'] = (vmn == ru['list'])
                    r['r50']['only_r50'] = len(ru['list'] - vmn)
                    r['r50']['only_vm'] = len(vmn - ru['list'])
            except Exception as e:  # noqa: BLE001
                r['r50']['unique_error'] = str(e)
        total_err += len(r['errors'])
        rows.append(r)
    print('| family | managers | carded base/dev | docs | man-shipped | config ent/files (KB) | installed | desc % | size | repo universe | R50 universe | R50 unique | same names | manifest |')
    print('|---|---|---|---|---|---|---|---|---|---|---|---|---|---|')
    for r in rows:
        print('| %s | %d | %d/%d | %d | %d | %d/%d (%.0f) | %d | %.1f | %d | %s | %s | %s | %s | %d |' % (
            r['family'], r['managers'], len(r['carded_baseline']), len(r['carded_dev']),
            len(r['docs_in_store']), len(r['man_with_manpage']),
            r['config_entries'], r['config_files'], r['config_bytes'] / 1024.0,
            r['installed'], r['desc_pct'], r['with_size'], r['repo_universe'],
            (r.get('r50') or {}).get('repo_universe'),
            (r.get('r50') or {}).get('unique'),
            (r.get('r50') or {}).get('same_names') if r['family'] != 'macos' else 'n/a',
            r['manifest_files']))
    print()
    for r in rows:
        print(r['family'], 'uncarded:', r['uncarded'], 'errors:', r['errors'],
              'managers:', r['managers_present'])
    print('total errors:', total_err)
    if '--write' in sys.argv:
        json.dump({'round': '2-R62', 'families': rows, 'errors': total_err},
                  open(OUT, 'w'), indent=1)
        print('wrote', OUT)


if __name__ == '__main__':
    main()
