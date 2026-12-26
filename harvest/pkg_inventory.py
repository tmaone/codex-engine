#!/usr/bin/env python3
"""2-R50 — package-manager landscape inventory across the family snapshots.

usage: harvest/pkg_inventory.py [--write]
Reads data/packages/<snap>/{_snapshot.json,managers.json,repo.json,trees.json,config.json,packages.jsonl,manifest.json}
and writes
  docs/2-research/data/program-surface/PKG-inventory.json  (surfaces × families)
  docs/2-research/data/program-surface/PKG-managers.json   (manager toolchain + card status + help/man)
  docs/2-research/data/program-surface/PKG-metadata.json   (installed metadata + repo universe + tree sizes)
"""
import collections
import json
import os
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ROOT = os.path.join(REPO, 'data', 'packages')
OUT = os.path.join(REPO, 'docs', '2-research', 'data', 'program-surface')
if os.path.join(REPO, 'harvest') not in sys.path:
    sys.path.insert(0, os.path.join(REPO, 'harvest'))
import snapselect  # noqa: E402
ORDER = ['macos', 'ubuntu', 'debian', 'fedora', 'arch', 'opensuse', 'gentoo', 'nixos', 'alpine']
KEY_TREES = ['dpkg-lib', 'dpkg-status', 'apt-lists', 'apt-cache', 'rpm-lib', 'rpm-sysimage', 'dnf-cache',
             'pacman-lib', 'pacman-local', 'pacman-sync', 'pacman-cache', 'zypp-lib',
             'gentoo-vdb', 'gentoo-repos', 'nix-store', 'nix-var', 'apk-db',
             'homebrew-prefix', 'homebrew-cellar', 'homebrew-caskroom', 'homebrew-etc',
             'homebrew-cache', 'homebrew-share-man']
PRIMARY = {'ubuntu': 'dpkg-lib', 'debian': 'dpkg-lib', 'fedora': 'rpm-sysimage', 'opensuse': 'rpm-sysimage',
           'arch': 'pacman-local', 'gentoo': 'gentoo-vdb', 'nixos': 'nix-store', 'alpine': 'apk-db',
           'macos': 'homebrew-prefix'}


def main():
    fams = {}
    # 2-R62: one snapshot per canonical family (VM/host over container), snapselect rule
    for c in snapselect.select(roots=[ROOT]):
        snap = c['snapshot']
        sdir = c['dir']
        sj = os.path.join(sdir, '_snapshot.json')
        if not os.path.isfile(sj):
            continue
        s = json.load(open(sj))
        fam = s['family']
        mg = json.load(open(os.path.join(sdir, 'managers.json')))
        rp = json.load(open(os.path.join(sdir, 'repo.json')))
        tr = json.load(open(os.path.join(sdir, 'trees.json')))
        cf = json.load(open(os.path.join(sdir, 'config.json')))
        man = json.load(open(os.path.join(sdir, 'manifest.json')))
        pkgs = [json.loads(l) for l in open(os.path.join(sdir, 'packages.jsonl')) if l.strip()]
        with_desc = sum(1 for r in pkgs if r['summary'])
        with_size = sum(1 for r in pkgs if r['size_bytes'] is not None)
        with_home = sum(1 for r in pkgs if r['homepage'])
        with_maint = sum(1 for r in pkgs if r['maintainer'])
        by_mgr = collections.Counter(r['manager'] for r in pkgs)
        trees = {t['name']: {k: t[k] for k in ('path', 'exists', 'files', 'dirs', 'symlinks',
                                               'bytes', 'depth', 'capped', 'du_bytes')}
                 for t in tr['trees']}
        fams[fam] = {
            'snapshot': snap,
            'round': s.get('round'),
            'source': s.get('source') or c['source'],
            'os_release': s.get('os_release'),
            'image': s.get('image', ''),
            'managers': {
                'count': len(mg['present_names']),
                'present': mg['present_names'],
                'tools': [{k: m.get(k) for k in ('tool', 'path', 'version', 'man_pages_as_shipped',
                                                 'doc_dirs', 'help_bytes', 'help_truncated',
                                                 'card_baseline', 'card_dev', 'docs_in_store')}
                          for m in mg['present']],
                'absent_candidates': mg['absent_candidates'],
                'carded_baseline': [m['tool'] for m in mg['present'] if m.get('card_baseline')],
                'carded_dev': [m['tool'] for m in mg['present'] if m.get('card_dev')],
                'docs_in_store': [m['tool'] for m in mg['present'] if m.get('docs_in_store')],
                'uncarded': [m['tool'] for m in mg['present']
                             if not m.get('card_baseline') and not m.get('card_dev')],
                'with_man_as_shipped': [m['tool'] for m in mg['present']
                                        if m['man_pages_as_shipped'] not in ('none', '', None)],
                'with_help_captured': sum(1 for m in mg['present'] if m.get('help_captured')),
                'help_truncated': [m['tool'] for m in mg['present'] if m.get('help_truncated')],
            },
            'config': {k: cf.get(k) for k in ('entries', 'files', 'bytes', 'restricted', 'content_hashes')},
            'config_paths': [e['path'] for e in cf['entries_list']][:60],
            'installed': {
                'total': len(pkgs), 'by_manager': dict(by_mgr),
                'with_summary': with_desc, 'desc_pct': round(100.0 * with_desc / max(1, len(pkgs)), 1),
                'with_size': with_size, 'with_homepage': with_home,
                'with_maintainer': with_maint,
                'bytes_installed': sum(r['size_bytes'] or 0 for r in pkgs),
            },
            'repo': {'manager': rp.get('manager'), 'universe': rp.get('universe'),
                     'method': rp.get('method'), 'detail': rp.get('detail')},
            'trees': trees,
            'trees_key': {k: {'files': trees[k]['files'], 'bytes': trees[k]['bytes'],
                              'du_bytes': trees[k]['du_bytes']}
                          for k in KEY_TREES if k in trees and trees[k]['exists']},
            'primary_tree': PRIMARY.get(fam),
            'snapshot_files': man.get('files', 0),
            'snapshot_bytes': man.get('bytes', 0),
        }
    out = {'protocol': '25 §3 (system configuration landscape: package manifests T4) + 28 (claims: package subject)',
           'round': '2-R62', 'families': fams}
    if '--write' in sys.argv:
        os.makedirs(OUT, exist_ok=True)
        json.dump(out, open(os.path.join(OUT, 'PKG-inventory.json'), 'w'), indent=1)
        json.dump({'round': '2-R62', 'candidates': mg_candidates(fams),
                   'families': {f: fams[f]['managers'] for f in fams}},
                  open(os.path.join(OUT, 'PKG-managers.json'), 'w'), indent=1)
        json.dump({'round': '2-R62',
                   'sources': {f: {'snapshot': fams[f]['snapshot'], 'source': fams[f]['source']}
                               for f in fams},
                   'families': {f: {'installed': fams[f]['installed'], 'repo': fams[f]['repo'],
                                    'trees_key': fams[f]['trees_key'],
                                    'trees_total': sum(t['bytes'] for t in fams[f]['trees'].values()
                                                       if t['exists'] and t['du_bytes'] is None),
                                    'trees_du_total': sum((t['du_bytes'] or 0)
                                                          for t in fams[f]['trees'].values() if t['exists'])}
                                for f in fams}},
                  open(os.path.join(OUT, 'PKG-metadata.json'), 'w'), indent=1)

    # tables
    print('| family | managers | config entries (files) | installed | desc % | with size | repo universe | primary tree | files | MB |')
    print('|---|---|---|---|---|---|---|---|---|---|')
    for fam in ORDER:
        f = fams.get(fam)
        if not f:
            continue
        pt = f['primary_tree']
        t = f['trees_key'].get(pt, {})
        mb = (t.get('du_bytes') or t.get('bytes') or 0) / 1e6
        print('| %s | %d | %d (%d) | %d | %.1f | %d | %s | %s | %d | %.1f |' % (
            fam, f['managers']['count'], f['config']['entries'], f['config']['files'],
            f['installed']['total'], f['installed']['desc_pct'], f['installed']['with_size'],
            f['repo']['universe'], pt, t.get('files', 0), mb))
    print()
    for fam in ORDER:
        f = fams.get(fam)
        if not f:
            continue
        print(fam, 'managers:', f['managers']['present'])
        print('   carded base', f['managers']['carded_baseline'], 'dev', f['managers']['carded_dev'],
              'uncarded', f['managers']['uncarded'])
        print('   trees:', {k: (v['files'], round(v['bytes'] / 1e6, 2)) for k, v in f['trees'].items()
                            if v['exists']})


def mg_candidates(fams):
    c = set()
    for f in fams.values():
        c.update(f['managers']['present'])
        c.update(f['managers']['absent_candidates'])
    return sorted(c)


if __name__ == '__main__':
    main()
