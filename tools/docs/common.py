#!/usr/bin/env python3
"""Shared helpers for tools/docs (codex-engine documentation)."""
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DOCS = ROOT / 'docs'
IMPL = DOCS / 'implementation'
SPEC = IMPL / 'spec'
SECTIONS = SPEC / 'sections'
RECORDS = IMPL / 'records'
INDEX = IMPL / 'index'


def parse_front_matter(text):
    if text.startswith('---\n'):
        end = text.find('\n---\n', 4)
        if end != -1:
            meta = {}
            for line in text[4:end].splitlines():
                if ': ' in line:
                    k, _, v = line.partition(': ')
                    v = v.strip()
                    try:
                        meta[k] = json.loads(v)
                    except Exception:
                        meta[k] = v
            return meta, text[end + 5:].lstrip('\n')
    return {}, text


def tokens_of(text):
    return max(1, round(len(text) / 4))


def load_records():
    recs = []
    for f in sorted(RECORDS.glob('*/*.md')):
        meta, body = parse_front_matter(f.read_text())
        if 'id' not in meta:
            continue
        rec = dict(meta)
        rec['_file'] = str(f.relative_to(ROOT))
        rec['_body'] = body
        rec['_tokens'] = tokens_of(body)
        recs.append(rec)
    return recs


def load_sections():
    mf = json.loads((SPEC / 'manifest.json').read_text())
    secs = mf['sections']
    return secs


def section_order_key(addr):
    """Sort addresses: numeric chapter first by number, then sub; annexes after."""
    m = re.match(r'^(\d+)(?:\.(\w+))?$', addr)
    if m:
        return (0, int(m.group(1)), m.group(2) or '0')
    m = re.match(r'^([A-Z])(?:\.(\w+))?$', addr)
    if m:
        return (1, ord(m.group(1)), m.group(2) or '0')
    return (2, addr, '')


def iter_sections():
    """Yield (addr, title, path, text) for every chunk, in reading order."""
    mf = json.loads((SPEC / 'manifest.json').read_text())
    for s in mf['sections']:
        p = SECTIONS / s['file']
        yield s['addr'], s['title'], p, p.read_text()


def records_id_pattern(ids):
    return re.compile(r'(?<![\w-])(' + '|'.join(sorted(ids, key=len, reverse=True)) + r')(?![\w])')
