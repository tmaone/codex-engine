#!/usr/bin/env python3
"""R49 Part A: before/after table per family from DOCS-parse.json (2-R45 vs R49)."""
import json

before = json.load(open('/tmp/r49/DOCS-parse.before.json'))
after = json.load(open('docs/2-research/data/program-surface/DOCS-parse.json'))
print('| family | records before | after | +pages | program | system | development | new sections |')
print('|---|---|---|---|---|---|---|---|')
for fam in ('macos', 'ubuntu', 'debian', 'fedora', 'arch', 'opensuse', 'gentoo', 'nixos', 'alpine'):
    b = before['families'][fam]
    a = after['families'][fam]
    d = a['records'] - b['records']
    lb, la = b['by_level'], a['by_level']
    newsec = {k: v - b['by_section'].get(k, 0) for k, v in a['by_section'].items()
              if v - b['by_section'].get(k, 0) > 0}
    print('| %s | %d | %d | %+d | %d→%d | %d→%d | %d→%d | %s |' % (
        fam, b['records'], a['records'], d,
        lb.get('program', 0), la.get('program', 0),
        lb.get('system', 0), la.get('system', 0),
        lb.get('development', 0), la.get('development', 0),
        ', '.join('%s %+d' % (k, v) for k, v in sorted(newsec.items(), key=lambda kv: -kv[1])[:8])))
print()
print('totals before', before['records'], before['levels'], before['options'], before['errors'])
print('totals after ', after['records'], after['levels'], after['options'], after['errors'])
print('see_also before', before['see_also'], 'after', after['see_also'])
print('cross links before', before['cross_links'], 'after', after['cross_links'])
print('pages_with_options before', before['pages_with_options'], 'after', after['pages_with_options'])
print('mandoc', after['mandoc_crosscheck'])
