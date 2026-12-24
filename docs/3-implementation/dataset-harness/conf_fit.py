#!/usr/bin/env python3
"""2-R31 step 2 — calibration statistics for the ordinal vs numeric confidence question.

Reads CONF-pairs-macos.json / CONF-pairs-linux.json, computes per-feature-bucket hit rates against
the strings truth, fits a small logistic score (IRLS, numpy), and reports Brier scores + reliability
tables for: constant baseline | ordinal 3-bucket by n_sources | numeric logistic score.
5-fold cross-validation, folds assigned by a stable hash of (family, program, name) — no RNG state.
"""
import os, json, hashlib, collections
import numpy as np

OUTDIR = '/Users/mds/codex-engine/docs/2-research/data/program-surface/'
FEATS = ['n_sources', 'parsed', 'has_desc', 'arity', 'cons_k', 'fam_n']
FEATS2 = ['docs_sources', 'in_comp', 'in_mopt', 'parsed', 'has_desc', 'arity', 'cons_k', 'fam_n']
CAPS = {'n_sources': 3, 'cons_k': 6, 'fam_n': 9, 'docs_sources': 2}


def fdict(r):
    return {'n_sources': r['in_docs'] + r['in_comp'] + r['in_mopt'], 'parsed': r['parsed'],
            'has_desc': r['has_desc'], 'arity': r['arity'], 'cons_k': r['cons_k'], 'fam_n': r['fam_n'],
            'docs_sources': r['in_man'] + r['in_help'], 'in_comp': r['in_comp'], 'in_mopt': r['in_mopt']}


def xmat(rows, feats=None):
    feats = feats or FEATS
    X = np.zeros((len(rows), len(feats) + 1))
    X[:, 0] = 1.0
    for i, r in enumerate(rows):
        d = fdict(r)
        for j, f in enumerate(feats):
            v = float(d[f])
            if f in CAPS:
                v = min(v, CAPS[f]) / CAPS[f]
            X[i, j + 1] = v
    return X


def yvec(rows):
    return np.array([float(r['hit']) for r in rows])


def sig(z):
    return 1.0 / (1.0 + np.exp(-np.clip(z, -30, 30)))


def fit(X, y, l2=1e-3, iters=30):
    w = np.zeros(X.shape[1])
    for _ in range(iters):
        p = sig(X @ w)
        W = p * (1 - p) + 1e-9
        H = (X * W[:, None]).T @ X + l2 * np.eye(X.shape[1])
        g = X.T @ (y - p) - l2 * w
        w = w + np.linalg.solve(H, g)
    return w


def fold(r):
    h = hashlib.md5(('%s|%s|%s' % (r['family'], r['program'], r['name'])).encode()).hexdigest()
    return int(h, 16) % 5


def bucket_of(ns):
    return '1' if ns == 1 else ('2' if ns == 2 else '>=3')


def rate_tbl(rows, keyfn, order=None):
    g = collections.defaultdict(lambda: [0, 0])
    for r in rows:
        g[keyfn(r)][0] += 1
        g[keyfn(r)][1] += r['hit']
    keys = order if order is not None else sorted(g, key=str)
    out = []
    for k in keys:
        n, h = g.get(k, [0, 0])
        if n:
            out.append({'bucket': k, 'n': n, 'hit': h, 'rate': round(h / n, 4),
                        'vs_baseline_pp': None})
    return out


def analyse(rows, label):
    base = sum(r['hit'] for r in rows) / len(rows)
    res = {'label': label, 'n': len(rows), 'positive': sum(r['hit'] for r in rows),
           'baseline_rate': round(base, 4), 'tables': {}}
    for t in ('n_sources',):
        pass
    tab = rate_tbl(rows, lambda r: bucket_of(r['in_docs'] + r['in_comp'] + r['in_mopt']), ['1', '2', '>=3'])
    for t in tab:
        t['vs_baseline_pp'] = round(100 * (t['rate'] - base), 1)
    res['tables']['n_sources'] = tab
    res['tables']['source_combo'] = rate_tbl(rows, lambda r: '+'.join(
        s for s, f in (('man', 'in_man'), ('help', 'in_help'), ('comp', 'in_comp'), ('mandoc_opt', 'in_mopt'))
        if r[f]) or 'none')
    res['tables']['parsed'] = rate_tbl(rows, lambda r: 'parsed' if r['parsed'] else 'regex', ['parsed', 'regex'])
    res['tables']['has_desc'] = rate_tbl(rows, lambda r: int(r['has_desc']), [0, 1])
    res['tables']['arity'] = rate_tbl(rows, lambda r: int(r['arity']), [0, 1])
    res['tables']['cons_k'] = rate_tbl(rows, lambda r: '0' if r['cons_k'] == 0 else ('1' if r['cons_k'] == 1 else ('2-3' if r['cons_k'] <= 3 else '>=4')), ['0', '1', '2-3', '>=4'])
    res['tables']['fam_n'] = rate_tbl(rows, lambda r: '1' if r['fam_n'] <= 1 else ('2-4' if r['fam_n'] <= 4 else ('5-8' if r['fam_n'] <= 8 else '9')), ['1', '2-4', '5-8', '9'])
    for k, tab in res['tables'].items():
        for t in tab:
            t['vs_baseline_pp'] = round(100 * (t['rate'] - base), 1)

    X = xmat(rows, FEATS)
    X2 = xmat(rows, FEATS2)
    y = yvec(rows)
    fl = np.array([fold(r) for r in rows])
    p_ord = np.zeros(len(rows))
    p_doc = np.zeros(len(rows))
    p_num = np.zeros(len(rows))
    p_num2 = np.zeros(len(rows))
    for k in range(5):
        tr = fl != k
        te = fl == k
        acc = collections.defaultdict(lambda: [0, 0])
        accd = collections.defaultdict(lambda: [0, 0])
        for r, istr in zip(rows, tr):
            if istr:
                b = bucket_of(r['in_docs'] + r['in_comp'] + r['in_mopt'])
                acc[b][0] += 1
                acc[b][1] += r['hit']
                bd = min(r['in_man'] + r['in_help'], 2)
                accd[bd][0] += 1
                accd[bd][1] += r['hit']
        means = {b: (h / n if n else base) for b, (n, h) in acc.items()}
        meansd = {b: (h / n if n else base) for b, (n, h) in accd.items()}
        for i in np.where(te)[0]:
            r = rows[i]
            p_ord[i] = means.get(bucket_of(r['in_docs'] + r['in_comp'] + r['in_mopt']), base)
            p_doc[i] = meansd.get(min(r['in_man'] + r['in_help'], 2), base)
        w = fit(X[tr], y[tr])
        p_num[te] = sig(X[te] @ w)
        w2 = fit(X2[tr], y[tr])
        p_num2[te] = sig(X2[te] @ w2)
    w_all = fit(X, y)
    w2_all = fit(X2, y)
    res['cv_brier'] = {
        'constant': round(float(np.mean((base - y) ** 2)), 5),
        'ordinal_3bucket_nsources': round(float(np.mean((p_ord - y) ** 2)), 5),
        'ordinal_3bucket_doc_sources': round(float(np.mean((p_doc - y) ** 2)), 5),
        'numeric_v1': round(float(np.mean((p_num - y) ** 2)), 5),
        'numeric_v2': round(float(np.mean((p_num2 - y) ** 2)), 5),
        'n': len(rows)}
    rel = []
    for lo in np.arange(0, 1.0, 0.1):
        hi = lo + 0.1
        idx = np.where((p_num2 >= lo) & (p_num2 < hi))[0]
        if len(idx):
            rel.append({'score_bin': '%.1f-%.1f' % (lo, hi), 'n': int(len(idx)),
                        'mean_predicted': round(float(p_num2[idx].mean()), 4),
                        'observed': round(float(y[idx].mean()), 4)})
    res['reliability_score_bins_cv'] = rel
    # display buckets over the v2 CV score
    db = []
    for name, lo, hi in (('very-low', 0.0, 0.15), ('low', 0.15, 0.35), ('medium', 0.35, 0.6), ('high', 0.6, 0.85), ('very-high', 0.85, 1.01)):
        idx = np.where((p_num2 >= lo) & (p_num2 < hi))[0]
        db.append({'bucket': name, 'range': [lo, min(hi, 1.0)], 'n': int(len(idx)),
                   'observed': (round(float(y[idx].mean()), 4) if len(idx) else None),
                   'mean_predicted': (round(float(p_num2[idx].mean()), 4) if len(idx) else None)})
    res['display_buckets_cv'] = db
    res['weights'] = {'intercept': round(float(w_all[0]), 4),
                      'terms': {f: round(float(v), 4) for f, v in zip(FEATS, w_all[1:])},
                      'caps': CAPS,
                      'note': 'score = sigmoid(intercept + sum(weight_i * min(feature_i, cap_i)/cap_i))'}
    res['weights_v2'] = {'intercept': round(float(w2_all[0]), 4),
                         'terms': {f: round(float(v), 4) for f, v in zip(FEATS2, w2_all[1:])},
                         'caps': CAPS,
                         'note': 'docs_sources = in_man + in_help (0-2); in_comp and in_mopt are separate terms because their evidence value differs by platform'}
    rates = [t['rate'] for t in res['tables']['n_sources']]
    res['monotone_n_sources'] = all(rates[i] <= rates[i + 1] for i in range(len(rates) - 1))
    res['_p_num'] = p_num2
    res['_w'] = w2_all

    # ---- evidence-profile lookup: score = smoothed observed rate of the exact source profile
    def profile(r):
        return '+'.join(s for s, f in (('man', 'in_man'), ('help', 'in_help'), ('comp', 'in_comp'), ('mandoc_opt', 'in_mopt')) if r[f]) or 'none'

    p_prof = np.zeros(len(rows))
    M = 5.0
    for k in range(5):
        tr = fl != k
        te = fl == k
        acc = collections.defaultdict(lambda: [0, 0])
        for r, istr in zip(rows, tr):
            if istr:
                key = profile(r)
                acc[key][0] += 1
                acc[key][1] += r['hit']
        for i in np.where(te)[0]:
            n, h = acc.get(profile(rows[i]), [0, 0])
            p_prof[i] = (h + M * base) / (n + M)
    res['cv_brier']['profile_lookup'] = round(float(np.mean((p_prof - y) ** 2)), 5)
    res['profile_table'] = []
    for key, (n, h) in sorted(((r, (0, 0)) for r in []) or []):
        pass
    g = collections.defaultdict(lambda: [0, 0])
    for r in rows:
        g[profile(r)][0] += 1
        g[profile(r)][1] += r['hit']
    for key, (n, h) in sorted(g.items(), key=lambda kv: -kv[1][0]):
        res['profile_table'].append({'profile': key, 'n': n, 'rate': round(h / n, 4), 'hit': h})
    res['_p_prof'] = p_prof
    bands5 = [('very-high', 0.90, 1.01), ('high', 0.65, 0.90), ('medium', 0.40, 0.65), ('low', 0.10, 0.40), ('very-low', 0.0, 0.10)]
    res['bands5_profile_cv'] = []
    for name, lo, hi in bands5:
        idx = np.where((p_prof >= lo) & (p_prof < hi))[0]
        res['bands5_profile_cv'].append({'bucket': name, 'range': [float(lo), float(min(hi, 1.0))], 'n': int(len(idx)),
                                         'observed': (round(float(y[idx].mean()), 4) if len(idx) else None),
                                         'mean_score': (round(float(p_prof[idx].mean()), 4) if len(idx) else None)})
    bands3 = [('high', 0.65, 1.01), ('medium', 0.40, 0.65), ('low', 0.0, 0.40)]
    res['bands3_profile_cv'] = []
    for name, lo, hi in bands3:
        idx = np.where((p_prof >= lo) & (p_prof < hi))[0]
        res['bands3_profile_cv'].append({'bucket': name, 'range': [lo, min(hi, 1.0)], 'n': int(len(idx)),
                                         'observed': (round(float(y[idx].mean()), 4) if len(idx) else None),
                                         'mean_score': (round(float(p_prof[idx].mean()), 4) if len(idx) else None)})
    return res


def main():
    out = {'meta': {'report': '2-R31 confidence calibration', 'unit': '(family, program, long option name)',
                    'truth': 'strings -a token hit in the shipped binary; recall-limited so every rate is a LOWER bound',
                    'bucket_rule': 'ordinal 3-bucket by n_sources = in_docs + in_comp + in_mopt: 1 / 2 / >=3',
                    'cv': '5-fold, fold = md5(family|program|name) % 5'},
           'platforms': {}}
    store = {}
    for which in ('macos', 'linux'):
        rows = json.load(open(OUTDIR + 'CONF-pairs-%s.json' % which))['rows']
        res = analyse(rows, which)
        store[which] = (rows, res.pop('_p_num'), res.pop('_w'))
        res.pop('_p_prof', None)
        out['platforms'][which] = res
        print('==', which, 'n', res['n'], 'baseline', res['baseline_rate'], 'brier', res['cv_brier'])
        print(' n_sources', [(t['bucket'], t['n'], t['rate']) for t in res['tables']['n_sources']])
        print(' weights', res['weights']['intercept'], res['weights']['terms'])
        print(' monotone', res['monotone_n_sources'])
        for k in ('parsed', 'has_desc', 'arity', 'cons_k', 'fam_n', 'source_combo'):
            print(' ', k, [(t['bucket'], t['n'], t['rate']) for t in res['tables'][k]])
        print(' score bins', [(b['score_bin'], b['n'], b['observed']) for b in res['reliability_score_bins_cv']])

    # cross-platform transfer of the weight vector
    for tgt, src in (('linux', 'macos'), ('macos', 'linux')):
        rows, _, _ = store[tgt]
        w = store[src][2]
        X = xmat(rows, FEATS2)
        y = yvec(rows)
        b = float(np.mean((sig(X @ w) - y) ** 2))
        out.setdefault('cross_platform_transfer', {})['%s_from_%s' % (tgt, src)] = round(b, 5)
    json.dump(out, open(OUTDIR + 'CONF-calibration.json', 'w'), indent=1)
    print('transfer', out['cross_platform_transfer'])
    print('wrote CONF-calibration.json')


if __name__ == '__main__':
    main()
