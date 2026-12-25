#!/usr/bin/env python3
"""Compare DOCS-parse.json before/after R49 (per family)."""
import json, sys

before = json.load(open('/tmp/r49/DOCS-parse.before.json'))
after = json.load(open('docs/2-research/data/program-surface/DOCS-parse.json'))
for fam in sorted(set(before['families']) | set(after['families'])):
    b = before['families'].get(fam, {})
    a = after['families'].get(fam, {})
    if b.get('records') == a.get('records'):
        continue
    print('==', fam, 'records', b.get('records'), '->', a.get('records'))
    for k in ('errors', 'n_options', 'with_options', 'with_files', 'with_env', 'n_cards', 'n_config',
              'n_knobs', 'see_also_resolved', 'see_also_stubs', 'words_desc'):
        if b.get(k) != a.get(k):
            print('   %-16s %s -> %s' % (k, b.get(k), a.get(k)))
    print('   levels', b.get('by_level'), '->', a.get('by_level'))
print('TOTAL before', before['records'], before['levels'], before['options'])
print('TOTAL after ', after['records'], after['levels'], after['options'])
