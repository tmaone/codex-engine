import json, sys
for tag, p in (('before', '/tmp/r49/DOCS-parse.before.json'), ('after', 'docs/2-research/data/program-surface/DOCS-parse.json')):
    d = json.load(open(p))
    print(tag, {f: (b.get('n_config'), b.get('records')) for f, b in sorted(d['families'].items())})
    print('  sum n_config', sum(b.get('n_config', 0) for b in d['families'].values()))
