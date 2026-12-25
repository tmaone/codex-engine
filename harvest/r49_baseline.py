#!/usr/bin/env python3
"""2-R49 Part A — reconcile the baseline snapshots after the symlink-man-page fix.

For the six affected families: keep the 2-R45 fetch records in `_snapshot.json` (they are not
reproduced by organize.py), add an `r49_correction` block (doc pages + sections before/after,
resolved/unresolved tar links, duplicates of the 2-R45 fetch) and write `OS-fix.json`.
"""
import json, os, sys, datetime
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tar_link_audit as tla

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PROG = os.path.join(REPO, 'data', 'programs')
BEFORE = '/tmp/r49'
OUT = os.path.join(REPO, 'docs', '2-research', 'data', 'program-surface', 'OS-fix.json')
SNAPS = {
    'ubuntu': 'ubuntu-26.04-arm64-2026-12-23',
    'debian': 'debian-13-arm64-2026-12-23',
    'fedora': 'fedora-45-arm64-2026-12-23',
    'arch': 'arch-arm64-2026-12-23',
    'opensuse': 'opensuse-tumbleweed-arm64-2026-12-23',
    'gentoo': 'gentoo-arm64-2026-12-23',
}

docb = json.load(open(os.path.join(BEFORE, 'DOCS-parse.before.json')))
doca = json.load(open(os.path.join(REPO, 'docs/2-research/data/program-surface/DOCS-parse.json')))
R48_EST = {'ubuntu': 483, 'debian': 579, 'fedora': 1305, 'arch': 7067,
           'opensuse': 1224, 'gentoo': 6874}

rows = []
for fam, snap in SNAPS.items():
    sdir = os.path.join(PROG, snap)
    snapj = json.load(open(os.path.join(sdir, '_snapshot.json')))
    old = json.load(open(os.path.join(BEFORE, snap + '.snapshot.before.json')))
    for k in ('added_for_docs', 'docs_as_shipped', 'docs_completed'):
        if k in old and k not in snapj:
            snapj[k] = old[k]
    audit = tla.scan(sdir)
    man_links = man_links_res = man_unres = 0
    for t, v in audit.items():
        if not t.endswith('_man.tar'):
            continue
        man_links += v['man_links']
    v = audit.get('usr_share_man.tar', {})
    man_links_res = v.get('links_resolved', 0)
    man_unres = v.get('links_unresolved', 0)
    b, a = docb['families'][fam], doca['families'][fam]
    added = a['records'] - b['records']
    corr = {
        'round': '2-R49',
        'reason': 'harvest/organize.py dropped tar SYMLINK/HARDLINK man members (fixed in 2-R48, '
                  're-organized on the baseline in 2-R49)',
        'record_pages_before': b['records'], 'record_pages_after': a['records'],
        'pages_added': added,
        'sections_before': b['by_section'], 'sections_after': a['by_section'],
        'levels_before': b['by_level'], 'levels_after': a['by_level'],
        'man_symlink_members': man_links,
        'man_symlinks_unresolved': sum(v['links_unresolved'] for t, v in audit.items()
                                       if t.startswith('usr_share_man')),
        'duplicates_of_2R45_fetch': None,
        'note': 'docs_as_shipped / docs_completed / added_for_docs (2-R45) are the pre-fix '
                'records and undercount the as-shipped tree; the parse page counts above are '
                'the current numbers (data/docs + DOCS-parse.json)',
        'reparsed_at': doca.get('generated_at'),
    }
    snapj['r49_correction'] = corr
    json.dump(snapj, open(os.path.join(sdir, '_snapshot.json'), 'w'), indent=1)
    rows.append({
        'family': fam, 'snapshot': snap,
        'records_before': b['records'], 'records_after': a['records'], 'pages_added': added,
        'r48_tar_link_estimate': R48_EST[fam],
        'man_symlink_members': man_links,
        'man_symlinks_unresolved': corr['man_symlinks_unresolved'],
        'duplicates_of_2R45_fetch': man_links - corr['man_symlinks_unresolved'] - added,
        'levels_before': b['by_level'], 'levels_after': a['by_level'],
        'new_sections': {k: v - b['by_section'].get(k, 0) for k, v in a['by_section'].items()
                         if v - b['by_section'].get(k, 0) > 0},
    })

tot = {
    'records_before': docb['records'], 'records_after': doca['records'],
    'pages_added': doca['records'] - docb['records'],
    'r48_tar_link_estimate': sum(R48_EST.values()),
    'levels_before': docb['levels'], 'levels_after': doca['levels'],
    'options_before': docb['options'], 'options_after': doca['options'],
    'see_also_before': docb['see_also'], 'see_also_after': doca['see_also'],
    'cross_links_before': docb['cross_links'], 'cross_links_after': doca['cross_links'],
    'errors': doca['errors'],
    'unaffected': {'macos': doca['families']['macos']['records'],
                   'nixos': doca['families']['nixos']['records'],
                   'alpine': doca['families']['alpine']['records']},
}
out = {
    'protocol': '22 §6 (organize) / 27 §4 (parse)',
    'round': '2-R49 Part A',
    'generated_at': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
    'fix': 'harvest/organize.py dereferences tar SYMLINK/LNKTYPE man members (2-R48); re-run on '
           'the 6 affected baseline snapshots from raw/tar + probes/docs/parse.py full corpus',
    'parse_summary': {'round': doca.get('round'), 'generated_at': doca.get('generated_at'),
                      'wall_seconds': doca.get('wall_seconds'), 'workers': doca.get('workers'),
                      'mandoc_crosscheck': doca.get('mandoc_crosscheck'),
                      'failure_count': doca.get('failure_count')},
    'per_family': rows, 'totals': tot,
}
os.makedirs(os.path.dirname(OUT), exist_ok=True)
json.dump(out, open(OUT, 'w'), indent=1)
print(json.dumps(out['totals'], indent=1))
for r in rows:
    print('%-9s %6d -> %6d  +%5d (est %5d, links %5d, unres %3d, dup %4d)' % (
        r['family'], r['records_before'], r['records_after'], r['pages_added'],
        r['r48_tar_link_estimate'], r['man_symlink_members'], r['man_symlinks_unresolved'],
        r['duplicates_of_2R45_fetch']))
