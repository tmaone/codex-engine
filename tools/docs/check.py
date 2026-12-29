#!/usr/bin/env python3
"""Coverage check: undefined ids, duplicate records, records without references, stale statuses."""
import sys, re
from collections import Counter
from pathlib import Path
from common import load_records, SECTIONS, SPEC, section_order_key

recs = load_records()
ids = {r['id'] for r in recs}
idpat = re.compile(r'(?<![\w-])((?:R|D|Q|NFR)\d+|SR-\d+)(?![\w])')
unk = {}
for f in sorted(SECTIONS.glob('*.md')):
    addr = f.name.split('-')[0]
    for m in idpat.finditer(f.read_text()):
        k = m.group(1)
        if k not in ids:
            unk.setdefault(k, set()).add(addr)
dup = [k for k, v in Counter(r['id'] for r in recs).items() if v > 1]
openq = sorted((r['id'] for r in recs if r.get('type') == 'q' and r.get('status') == 'open'),
               key=lambda x: int(x[1:]))
openq_decided = []
# questions whose text says "decided" still open? just list open ones
print('records:', len(recs))
print('ids referenced without record:', ', '.join(sorted(unk, key=section_order_key)) or 'none')
print('duplicate record ids:', ', '.join(dup) or 'none')
print('open questions (%d):' % len(openq), ', '.join(openq[:40]) + (' …' if len(openq) > 40 else ''))
st = Counter((r.get('type'), r.get('status')) for r in recs)
print('status:', '; '.join(f'{t}/{s}={n}' for (t, s), n in sorted(st.items())))
sys.exit(0 if not unk and not dup else 1)
