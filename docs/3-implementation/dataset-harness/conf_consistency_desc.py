#!/usr/bin/env python3
"""2-R31 steps 3-4 — internal-consistency cross-check (EVAL-150, 2B P2 gate output vs the
deterministic doc-regex names) and description sentence-support distributions per doc kind.

No external truth is used here: agreement with the deterministic source set is the second
reliability signal; description support is the numeric evidence for the description field.
Writes CONF-consistency.json and CONF-desc-score.json.
"""
import os, re, json, gzip, bz2, lzma, collections, subprocess

OUTDIR = '/Users/mds/codex-engine/docs/2-research/data/program-surface/'
ROOT = '/Users/mds/codex-engine/'
OPT_RE = re.compile(r'(?<![\w-])(--[A-Za-z0-9][-A-Za-z0-9_]*|-[A-Za-z])(?![\w-])')


def read_text(p, cap=400000):
    try:
        raw = open(p, 'rb').read()
        if p.endswith('.gz'):
            raw = gzip.decompress(raw)
        elif p.endswith('.bz2'):
            raw = bz2.decompress(raw)
        elif p.endswith('.xz'):
            raw = lzma.decompress(raw)
    except Exception:
        return ''
    t = raw[:cap].decode('utf-8', 'replace')
    return re.sub(r'.\x08', '', t).replace('\\fB', '').replace('\\fI', '').replace('\\fR', '').replace('\\-', '-')


def norm(name):
    """All option spellings inside one model name string ('-h, --help' / '-o=file' / '-d del')."""
    s = (name or '').strip()
    out = []
    for tok in re.split(r'[,\s]+', s):
        tok = tok.split('=')[0].split('[')[0].strip()
        if tok.startswith('-'):
            out.append(tok)
    return out


def q(xs, p):
    if not xs:
        return None
    xs = sorted(xs)
    i = min(len(xs) - 1, max(0, int(round(p * (len(xs) - 1)))))
    return round(xs[i], 4)


def consistency():
    evalset = {json.loads(l)['id']: json.loads(l) for l in open(OUTDIR + 'EVAL-set-150.jsonl')}
    runs = [json.loads(l) for l in open(OUTDIR + 'EVAL150-2B-p2gate.jsonl')]
    docs = []
    for r in runs:
        s = evalset.get(r['id'])
        if not s:
            continue
        try:
            out = json.loads(r.get('text_out') or '')
        except Exception:
            docs.append({'id': r['id'], 'kind': s['kind'], 'family': s['family'], 'program': s['program'],
                         'valid_json': False, 'precision': None, 'recall': None, 'n_model': 0, 'n_det': len(det(s))})
            continue
        model = []
        for o in (out.get('options') or []):
            if isinstance(o, dict):
                model.extend(norm(o.get('name')))
        d = det(s)
        inter = set(model) & d
        docs.append({'id': r['id'], 'kind': s['kind'], 'family': s['family'], 'program': s['program'],
                     'valid_json': True, 'n_model': len(model), 'n_det': len(d),
                     'n_agree': len(inter),
                     'precision': (round(len(inter) / len(model), 4) if (model and d) else None),
                     'recall': round(len(inter) / len(d), 4) if d else None,
                     'gate_dropped': r.get('gate_dropped_names', 0)})
    out = {'meta': {'report': '2-R31 step 3 internal consistency', 'model': '2B P2, post-gate output (EVAL150-2B-p2gate.jsonl)',
                    'deterministic_set': 'OPT_RE over the doc file named in EVAL-set-150.jsonl (man or help text)',
                    'note': 'precision/recall of the model option list against the deterministic doc-regex set, per doc; no external truth'},
           'n_docs': len(docs)}
    for kind in ('man', 'help', 'sub', 'all'):
        dd = [x for x in docs if kind == 'all' or x['kind'] == kind]
        v = [x for x in dd if x['valid_json']]
        pr = [x['precision'] for x in v if x['precision'] is not None]
        rc = [x['recall'] for x in v if x['recall'] is not None]
        out[kind] = {'n': len(dd), 'valid': len(v),
                     'precision_mean': round(sum(pr) / len(pr), 4) if pr else None,
                     'precision_p10': q(pr, .1), 'precision_median': q(pr, .5), 'precision_p90': q(pr, .9),
                     'recall_mean': round(sum(rc) / len(rc), 4) if rc else None,
                     'recall_median': q(rc, .5),
                     'share_precision_1': round(sum(1 for p in pr if p == 1.0) / len(pr), 4) if pr else None,
                     'share_docs_no_det': round(sum(1 for x in v if x['n_det'] == 0) / len(v), 4) if v else None,
                     'mean_model_names': round(sum(x['n_model'] for x in v) / len(v), 2) if v else None,
                     'mean_det_names': round(sum(x['n_det'] for x in v) / len(v), 2) if v else None}
    # by family (kind=all)
    fam = collections.defaultdict(list)
    for x in docs:
        if x['valid_json'] and x['precision'] is not None:
            fam[x['family'].replace('-arm64-2026-12-23', '')].append(x['precision'])
    out['by_family'] = {k: {'n': len(v), 'precision_mean': round(sum(v) / len(v), 4)} for k, v in sorted(fam.items())}
    out['docs'] = docs
    json.dump(out, open(OUTDIR + 'CONF-consistency.json', 'w'), indent=1)
    print('consistency', {k: (out[k]['n'], out[k]['precision_mean'], out[k]['recall_median'], out[k]['share_precision_1']) for k in ('man', 'help', 'sub', 'all')})


DET = {}

def det(s):
    key = s['id']
    if key in DET:
        return DET[key]
    t = ''
    if s.get('path') and '/man/' in s['path']:
        try:
            raw = open(ROOT + s['path'], 'rb').read()
            if s['path'].endswith('.gz'):
                raw = gzip.decompress(raw)
            elif s['path'].endswith('.bz2'):
                raw = bz2.decompress(raw)
            elif s['path'].endswith('.xz'):
                raw = lzma.decompress(raw)
            p = subprocess.run(['mandoc', '-T', 'ascii'], input=raw, capture_output=True, timeout=60)
            if p.returncode == 0 and p.stdout.strip():
                t = p.stdout.decode('utf-8', 'replace')
        except Exception:
            t = ''
    if not t:
        t = read_text(ROOT + s['path']) if s.get('path') else ''
    DET[key] = set(m.group(1) for m in OPT_RE.finditer(t))
    return DET[key]


def desc():
    d = json.load(open(OUTDIR + 'DESC-score.json'))
    docs = d['docs']
    out = {'meta': {'report': '2-R31 step 4 description support', 'source': 'DESC-score.json (2-R30, 50-doc sample)',
                    'support_rule': 'sentence content tokens found in the doc token set; sentence supported at >= 0.8; floor/expanded are verbatim extracts (support 1.0 by construction)'},
           'buckets': {}}
    for b in ('thin', 'normal', 'long', 'all'):
        dd = [x for x in docs if b == 'all' or x['bucket'] == b]
        row = {'n': len(dd)}
        for m in ('synth', 'compress'):
            v = [x[m] for x in dd if isinstance(x.get(m), dict)]
            ok = [x for x in v if x.get('valid_json') and (x.get('n_sentences') or 0) > 0]
            for met in ('pct_sentences_supported_strict', 'pct_sentences_supported_loose'):
                xs = [x[met] for x in ok if x.get(met) is not None]
                row['%s_%s' % (m, met)] = {'n': len(xs), 'mean': round(sum(xs) / len(xs), 4) if xs else None,
                                            'p10': q(xs, .1), 'median': q(xs, .5), 'p90': q(xs, .9),
                                            'share_ge_0_8': round(sum(1 for x in xs if x >= 0.8) / len(xs), 4) if xs else None}
            row['%s_valid_n' % m] = len(ok)
            row['%s_invalid_n' % m] = len(v) - len(ok)
        out['buckets'][b] = row
    # gate threshold table (DESC-gate.json, already measured in 2-R30) — passed through for the report
    g = json.load(open(OUTDIR + 'DESC-gate.json'))
    out['gate_methods'] = {m: {'n_valid_docs': v.get('n_valid_docs'),
                               'thresholds': {k: {'pct_sentences_kept': t.get('pct_sentences_kept'),
                                                   'docs_keep_ge_200_words': t.get('docs_keep_ge_200_words'),
                                                   'docs_keep_0_words': t.get('docs_keep_0_words')}
                                              for k, t in (v.get('thresholds') or {}).items()}}
                          for m, v in (g.get('methods') or {}).items()}
    json.dump(out, open(OUTDIR + 'CONF-desc-score.json', 'w'), indent=1)
    print('desc buckets', {b: (v['n'], (v.get('synth_pct_sentences_supported_strict') or {}).get('median'),
                               (v.get('synth_pct_sentences_supported_strict') or {}).get('mean'))
                           for b, v in out['buckets'].items()})


if __name__ == '__main__':
    consistency()
    desc()
