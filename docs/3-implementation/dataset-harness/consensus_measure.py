#!/usr/bin/env python3
"""C-consensus measurement (2-R29).

Consumes the cache written by consensus_lib.py and measures, for the 9 family snapshots:
  1. shared surface (names in >= 3 families) and the core (>= 5), pair overlap counts
  2. per-name option sets from docs regex / completions / mandoc, agreement statistics
  3. implementation identity (busybox / uutils / gnu / bsd / mawk ...) and its effect on agreement
  4. predictive value of consensus against the 2-R28 truth sources (macOS strings, Linux strings
     sample, completions) at thresholds k = 1, 2, 3, 5
Writes CONSENSUS-*.json under docs/2-research/data/program-surface/.

usage: consensus_measure.py [--cache <json>]
Deterministic; no network, no LLM.
"""
import os, sys, json, re, collections, itertools

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)
import consensus_lib as cl

DOCS = 'docs/2-research/data/program-surface'
FAMS = cl.FAMS
STR_SHAPE = re.compile(r'^--[a-z][a-z0-9-]{2,}$')     # 2-R28 strings probe regex shape


def short(famdir):
    return famdir.split('-arm64')[0]


def load(cache=None):
    cache = cache or cl.CACHE
    raw = json.load(open(cache))
    names = cl.load_names()
    recs = collections.defaultdict(dict)          # name -> {fam_short: rec}
    present = collections.Counter()               # name -> #families present
    for d, s in names.items():
        for n in s:
            present[n] += 1
    for k, v in raw.items():
        famdir, name = k.split('\t')
        recs[name][short(famdir)] = v
    return recs, present, names


def longs(rec, src):
    if src == 'docs':
        return set(rec.get('docs_long') or [])
    if src == 'docs_raw':
        return set(rec.get('docs_long_raw') or [])
    if src == 'completions':
        return set(rec.get('comp_long') or [])
    if src == 'mandoc':
        return set(rec.get('mandoc_long') or [])
    if src == 'mandoc_fl':
        return set(rec.get('mandoc_fl_long') or [])
    if src == 'union':
        return set(rec.get('docs_long') or []) | set(rec.get('comp_long') or []) | \
               set(rec.get('mandoc_long') or [])
    raise KeyError(src)


def present_fn(src):
    if src == 'docs':
        return lambda r: bool(r.get('has_docs'))
    if src == 'union':
        return lambda r: bool(r.get('has_docs') or r.get('comp_long') or r.get('mandoc_long'))
    if src == 'completions':
        return lambda r: bool(r.get('comp_long'))
    if src == 'mandoc':
        return lambda r: bool(r.get('mandoc_long'))
    return lambda r: True


# ------------------------------------------------------------------ implementation class
def impl_class(rec):
    v = set(rec.get('vendor') or [])
    owner = (rec.get('owner') or '').lower()
    rp = (rec.get('real_path') or '')
    base = os.path.basename(rp).lower()
    if 'busybox' in v or 'busybox' in owner or 'busybox' in base:
        return 'busybox'
    if 'toybox' in v or 'toybox' in owner:
        return 'toybox'
    if 'uutils' in v or 'coreutils-rs' in owner or 'uutils' in owner:
        return 'uutils'
    if base in ('mawk', 'gawk', 'nawk'):
        return base
    if 'mawk' in owner:
        return 'mawk'
    if 'gawk' in owner:
        return 'gawk'
    # explicit text evidence wins over the packager's owner string
    if 'gnu' in v and 'bsd' not in v:
        return 'gnu'
    if 'bsd' in v and 'gnu' not in v:
        return 'bsd'
    if owner.startswith('com.apple') or 'apple' in v:
        return 'gnu' if 'gnu' in v else 'bsd'
    if 'gnu' in v:
        return 'gnu'
    if 'bsd' in v:
        return 'bsd'
    if 'coreutils' in owner:
        return 'gnu'
    return None


# ------------------------------------------------------------------ agreement tables
def agreement(recs, names_sel, src):
    """Returns (pairs_by_k, pairs_by_ratio, per_name) for `src`.

    k = number of families (where the program is present AND the source has anything for it)
    whose option set contains the option. Also computes k_all over all families where the
    program is present (no source filter)."""
    pfn = present_fn(src)
    hist = collections.Counter()          # k -> count
    hist_n = collections.Counter()        # n -> count of pairs with that denominator
    deficit = collections.Counter()       # n - k -> count (n >= 2)
    per_name = {}
    contested = []
    unique_examples = collections.defaultdict(list)
    for name in sorted(names_sel):
        fams_all = [f for f in FAMS if f in recs[name]]
        fams = [f for f in fams_all if pfn(recs[name][f])]
        sets = {f: longs(recs[name][f], src) for f in fams}
        union = set().union(*sets.values()) if sets else set()
        kd = {}
        for o in union:
            k = sum(1 for f in fams if o in sets[f])
            k_all = sum(1 for f in fams_all if o in sets.get(f, set()))
            kd[o] = (k, k_all)
            hist[k] += 1
            hist_n[len(fams)] += 1
            if len(fams) >= 2:
                deficit[len(fams) - k] += 1
            if k == 1:
                for f in fams:
                    if o in sets[f]:
                        unique_examples[f].append((name, o, len(fams)))
            if k >= 2 and len(fams) - k >= 2:
                contested.append({'program': name, 'option': o, 'k': k, 'n': len(fams),
                                  'k_all': k_all, 'n_all': len(fams_all),
                                  'in': [f for f in fams if o in sets[f]],
                                  'out': [f for f in fams if o not in sets[f]]})
        per_name[name] = {'n_fams': len(fams_all), 'n_fams_src': len(fams),
                          'n_fams_docs': sum(1 for f in fams_all if recs[name][f].get('has_docs')),
                          'n_opts': len(union),
                          'n_opts_k1': sum(1 for o, (k, _) in kd.items() if k == 1),
                          'n_opts_k2plus': sum(1 for o, (k, _) in kd.items() if k >= 2),
                          'n_opts_unanimous': sum(1 for o, (k, _) in kd.items() if k == len(fams) and len(fams) >= 2)}
    return hist, hist_n, per_name, contested, unique_examples, deficit


def jaccard_matrix(recs, names_sel, src, require_docs=False):
    """Pooled and mean per-name Jaccard for each family pair over names both families have."""
    pooled_i = collections.Counter(); pooled_u = collections.Counter()
    js = collections.defaultdict(list)
    for name in names_sel:
        sets = {}
        for f in FAMS:
            if f not in recs[name]:
                continue
            r = recs[name][f]
            if require_docs and not r.get('has_docs'):
                continue
            s = longs(r, src)
            if not s:
                continue
            sets[f] = s
        for a, b in itertools.combinations(sets, 2):
            A, B = sets[a], sets[b]
            i, u = len(A & B), len(A | B)
            if u == 0:
                continue
            pooled_i[(a, b)] += i
            pooled_u[(a, b)] += u
            js[(a, b)].append(i / u)
    pooled = {}; mean = {}
    for a, b in itertools.combinations(FAMS, 2):
        pooled['%s|%s' % (a, b)] = round(pooled_i[(a, b)] / pooled_u[(a, b)], 4) if pooled_u[(a, b)] else None
        v = sorted(js[(a, b)])
        mean['%s|%s' % (a, b)] = round(sum(v) / len(v), 4) if v else None
    return pooled, mean, {('%s|%s' % k): len(v) for k, v in js.items()}


# ------------------------------------------------------------------ main
def main():
    recs, present, names_by_fam = load()
    shared = sorted(n for n, c in present.items() if c >= 3)
    core = [n for n in shared if present[n] >= 5]
    universal = [n for n in shared if present[n] == 9]
    fam_short = list(FAMS)
    classes = {}
    for name in shared:
        for f in fam_short:
            if f in recs[name]:
                c = impl_class(recs[name][f])
                if c:
                    classes[(name, f)] = c

    # ---------------- 1. surface
    pair_counts = {}
    for a, b in itertools.combinations(fam_short, 2):
        pair_counts['%s|%s' % (a, b)] = sum(1 for n in shared if b in recs[n] and a in recs[n])
    pair_counts_all = {}
    for a, b in itertools.combinations(fam_short, 2):
        pair_counts_all['%s|%s' % (a, b)] = sum(1 for n in present if n in recs and b in recs[n] and a in recs[n])
    surface = {
        'meta': {'report': '2-R29 cross-family consensus, section 1 (shared surface)',
                 'families': fam_short, 'source': 'data/programs/<family>-arm64-2026-12-23/programs.jsonl'},
        'per_family_programs': {f: sum(1 for n in present if f in recs[n]) for f in fam_short},
        'distinct_names': len(present),
        'presence_histogram': {str(k): v for k, v in sorted(collections.Counter(present.values()).items())},
        'shared_ge3': len(shared),
        'core_ge5': len(core),
        'universal_9': len(universal),
        'thresholds': {('>=' + str(k)): sum(1 for c in present.values() if c >= k) for k in (2, 3, 4, 5, 6, 7, 8, 9)},
        'pair_shared_names': pair_counts,          # among shared (>=3) names
        'pair_all_names': pair_counts_all,
        'shared_names': shared,
        'core_names': core,
    }
    json.dump(surface, open(os.path.join(DOCS, 'CONSENSUS-surface.json'), 'w'), indent=1)
    print('surface: distinct', len(present), 'shared>=3', len(shared), 'core>=5', len(core),
          'universal', len(universal))

    # ---------------- 2. agreement
    agreement_out = {'meta': {'report': '2-R29 cross-family consensus, section 2 (option agreement)',
                              'sources': {'docs': 'OPT_RE over decompressed man+help, roff-unescaped',
                                          'completions': 'census_completions parsers (zsh/fish/bash)',
                                          'mandoc': 'mandoc -T tree, tokens inside OPTIONS sections/subsections',
                                          'union': 'docs | completions | mandoc'},
                              'k_definition': 'k = number of families whose source set contains the option; '
                                              'denominator n = families where the program is present and the '
                                              'source has data (docs: any man/help text)'},
                     'sources': {}}
    for src in ('docs', 'union', 'completions', 'mandoc'):
        hist, hist_n, per_name, contested, uniq, deficit = agreement(recs, shared, src)
        # universal-name histogram
        uhist, uhn, uper, ucont, uuniq, _ud = agreement(recs, universal, src)
        # agreement ratio buckets (k/n) for shared
        pfn = present_fn(src)
        buckets = collections.Counter()
        shares = collections.Counter()
        for name in shared:
            fams = [f for f in FAMS if f in recs[name] and pfn(recs[name][f])]
            sets = {f: longs(recs[name][f], src) for f in fams}
            union = set().union(*sets.values()) if sets else set()
            for o in union:
                k = sum(1 for f in fams if o in sets[f])
                n = len(fams)
                if n == 0:
                    continue
                r = k / n
                if k == 1 and n >= 2:
                    buckets['unique(k=1,n>=2)'] += 1
                elif k == n and n >= 2:
                    buckets['unanimous'] += 1
                elif r >= 0.75:
                    buckets['0.75<=ratio<1'] += 1
                elif r >= 0.5:
                    buckets['0.5<=ratio<0.75'] += 1
                else:
                    buckets['ratio<0.5,k>=2'] += 1
                shares['k=%d' % k] += 1
        # family-unique: counts per family and examples
        uniq_counts = {f: len(uniq[f]) for f in FAMS}
        uniq_top = {}
        for f in FAMS:
            ex = sorted(uniq[f], key=lambda x: (-x[2], x[0], x[1]))
            # prefer examples from names present in many families
            uniq_top[f] = [{'program': p, 'option': o, 'n_fams': n} for p, o, n in ex[:12]]
        contested.sort(key=lambda c: (-min(c['k'], c['n'] - c['k']), -c['n'], -c['k'], c['program'], c['option']))
        per_contested = collections.Counter(c['program'] for c in contested)
        out = {
            'k_histogram': {str(k): v for k, v in sorted(hist.items())},
            'n_histogram': {str(k): v for k, v in sorted(hist_n.items())},
            'k_histogram_universal': {str(k): v for k, v in sorted(uhist.items())},
            'deficit_histogram': {str(k): v for k, v in sorted(deficit.items())},
            'ratio_buckets': dict(buckets),
            'k_distribution': dict(shares),
            'totals': {'pairs': sum(hist.values()), 'k1': hist.get(1, 0),
                       'ge2': sum(v for k, v in hist.items() if k >= 2),
                       'ge3': sum(v for k, v in hist.items() if k >= 3),
                       'ge5': sum(v for k, v in hist.items() if k >= 5),
                       'ge8': sum(v for k, v in hist.items() if k >= 8),
                       'k9': hist.get(9, 0),
                       'universal_pairs': sum(uhist.values()),
                       'universal_ge2': sum(v for k, v in uhist.items() if k >= 2),
                       'universal_ge3': sum(v for k, v in uhist.items() if k >= 3),
                       'universal_ge5': sum(v for k, v in uhist.items() if k >= 5),
                       'universal_ge8': sum(v for k, v in uhist.items() if k >= 8),
                       'universal_k9': uhist.get(9, 0)},
            'family_unique_counts': uniq_counts,
            'family_unique_examples': uniq_top,
            'contested_top': contested[:40],
            'contested_total': len(contested),
            'contested_by_program': dict(sorted(per_contested.items(), key=lambda x: -x[1])[:30]),
            'per_name': per_name,
        }
        agreement_out['sources'][src] = out
        print('---', src, 'pairs', sum(hist.values()), 'k1', hist.get(1, 0),
              'ge2', sum(v for k, v in hist.items() if k >= 2),
              'ge3', sum(v for k, v in hist.items() if k >= 3),
              'ge5', sum(v for k, v in hist.items() if k >= 5),
              'k9', hist.get(9, 0), '| universal pairs', sum(uhist.values()),
              dict(sorted(uhist.items())), '| contested', len(contested))

    # jaccard
    jd = {}
    for src, req in (('docs', False), ('union', False)):
        pooled, mean, cnt = jaccard_matrix(recs, shared, src)
        jd[src] = {'pooled': pooled, 'mean_per_name': mean, 'n_pairs': cnt}
    jd['docs_jaccard_core'] = jaccard_matrix(recs, core, 'docs', False)[0]
    jd['docs_jaccard_universal'] = jaccard_matrix(recs, universal, 'docs', False)[0]
    agreement_out['jaccard'] = jd

    # ---- short options (secondary; the long-option tables are the primary measure)
    si = su = 0
    sh_pairs = collections.Counter()
    for name in shared:
        sets = {f: set(recs[name][f].get('docs_short') or []) for f in FAMS
                if f in recs[name] and recs[name][f].get('has_docs')}
        sets = {f: s for f, s in sets.items() if s}
        union = set().union(*sets.values()) if sets else set()
        for o in union:
            k = sum(1 for f in sets if o in sets[f])
            sh_pairs['k=%d' % k] += 1
        for a, b in itertools.combinations(sets, 2):
            si += len(sets[a] & sets[b]); su += len(sets[a] | sets[b])
    agreement_out['short_options'] = {
        'note': 'docs_short from the same OPT_RE over man+help; single-letter collisions across '
                'implementations make k meaningless as support, reported for contrast only',
        'pairs': sum(sh_pairs.values()), 'k_distribution': dict(sorted(sh_pairs.items())),
        'pooled_jaccard': round(si / su, 4) if su else None}

    # ---- label-free divergence: per-name minimum pairwise docs Jaccard (pairs with union >= 5)
    div = collections.Counter()
    per_name_div = {}
    for name in shared:
        sets = {f: longs(recs[name][f], 'docs') for f in FAMS
                if f in recs[name] and recs[name][f].get('has_docs')}
        sets = {f: s for f, s in sets.items() if s}
        if len(sets) < 2:
            continue
        mn = None; mp = None
        for a, b in itertools.combinations(sets, 2):
            u = len(sets[a] | sets[b])
            if u < 5:
                continue
            j = len(sets[a] & sets[b]) / u
            if mn is None or j < mn:
                mn, mp = j, (a, b)
        if mp is None:
            continue
        per_name_div[name] = {'min_jaccard': round(mn, 4), 'pair': list(mp)}
        div['names_evaluated'] += 1
        for thr in (0.3, 0.5, 0.75, 0.9):
            if mn < thr:
                div['min_jaccard_lt_%s' % thr] += 1
    agreement_out['divergence'] = {'counts': dict(div),
                                   'examples_lt_0.5': sorted(
                                       [{'program': k, 'min_jaccard': v['min_jaccard'], 'pair': v['pair']}
                                        for k, v in per_name_div.items() if v['min_jaccard'] < 0.5],
                                       key=lambda x: x['min_jaccard'])[:25]}

    # ---- contested options classified as implementation split vs version drift (docs source)
    split_cats = collections.defaultdict(list)
    for name in shared:
        fams = [f for f in FAMS if f in recs[name] and recs[name][f].get('has_docs')]
        if len(fams) < 2:
            continue
        sets = {f: longs(recs[name][f], 'docs') for f in fams}
        gnu_fams = [f for f in fams if classes.get((name, f)) in ('gnu', 'uutils')]
        mac = 'macos-27.3'
        mac_cls = classes.get((name, mac))
        has_mac = mac in sets
        ng = len(gnu_fams)
        for o in set().union(*sets.values()):
            k = sum(1 for f in fams if o in sets[f]); n = len(fams)
            if k == n:
                continue
            kg = sum(1 for f in gnu_fams if o in sets[f])
            in_mac = has_mac and o in sets[mac]
            rec_e = {'program': name, 'option': o, 'k': k, 'n': n, 'k_gnu': kg, 'n_gnu': ng,
                     'in_mac': in_mac, 'in': [f for f in fams if o in sets[f]]}
            if k == 1:
                split_cats['family_unique'].append(rec_e)
            elif ng >= 2 and 0 < kg < ng:
                split_cats['version_drift_within_gnu'].append(rec_e)
            elif ng >= 2 and kg == ng and has_mac and mac_cls == 'bsd' and not in_mac:
                split_cats['gnu_unanimous_absent_on_bsd'].append(rec_e)
            elif ng >= 2 and mac_cls == 'bsd' and has_mac and in_mac and kg == 0:
                split_cats['bsd_only_absent_on_gnu'].append(rec_e)
            else:
                split_cats['other_partial'].append(rec_e)
    cats_out = {}
    for key in ('family_unique', 'version_drift_within_gnu', 'gnu_unanimous_absent_on_bsd',
                'bsd_only_absent_on_gnu', 'other_partial'):
        split_cats.setdefault(key, [])
    for c, rows in split_cats.items():
        rows2 = sorted(rows, key=lambda r: (-(r['n'] - r['k'] + r['k']), -r['n'], r['program'], r['option']))
        cats_out[c] = {'count': len(rows), 'top': rows2[:60]}
    agreement_out['contested_classified'] = cats_out
    # per-program split table for programs with macOS + >= 2 gnu-class documented families
    per_prog_split = {}
    for name in shared:
        fams = [f for f in FAMS if f in recs[name] and recs[name][f].get('has_docs')]
        gnu_fams = [f for f in fams if classes.get((name, f)) in ('gnu', 'uutils')]
        mac = 'macos-27.3'
        if mac not in fams or len(gnu_fams) < 2:
            continue
        sets = {f: longs(recs[name][f], 'docs') for f in fams}
        ng = len(gnu_fams); nm = len(sets[mac])
        c = collections.Counter()
        for o in set().union(*sets.values()):
            kg = sum(1 for f in gnu_fams if o in sets[f])
            in_mac = o in sets[mac]
            if kg == ng and in_mac:
                c['all_gnu_and_mac'] += 1
            elif kg == ng and not in_mac:
                c['gnu_unanimous_mac_absent'] += 1
            elif 0 < kg < ng and in_mac:
                c['gnu_partial_and_mac'] += 1
            elif 0 < kg < ng and not in_mac:
                c['gnu_partial_mac_absent'] += 1
            elif kg == 0 and in_mac:
                c['mac_only'] += 1
        per_prog_split[name] = {'gnu_fams': len(gnu_fams), 'mac_opts': nm, 'total_opts': len(set().union(*sets.values())),
                                **c}
    agreement_out['per_program_split'] = per_prog_split
    # ---- named examples, docs coverage, unanimity among well-documented names
    EXAMPLES = [('ls', '--color'), ('ls', '--hyperlink'), ('ls', '--time-style'), ('ls', '--zero'),
                ('ls', '--group-directories-first'), ('ls', '--long'), ('ls', '--quoting-style'),
                ('ls', '--hide'), ('grep', '--color'), ('grep', '--devices'), ('grep', '--perl-regexp'),
                ('grep', '--binary-files'), ('sed', '--sandbox'), ('sed', '--debug'), ('sed', '--in-place'),
                ('sed', '--null-data'), ('sed', '--binary'), ('awk', '--version'), ('awk', '--usage'),
                ('awk', '--csv'), ('awk', '--bignum'), ('tar', '--xattrs'), ('tar', '--zstd'),
                ('tar', '--exclude-vcs'), ('tar', '--numeric-owner'), ('diff', '--color'),
                ('diff', '--strip-trailing-cr'), ('diff', '--unified'), ('sort', '--debug'),
                ('sort', '--parallel'), ('sort', '--version-sort'), ('cp', '--reflink'), ('cp', '--parents'),
                ('ps', '--forest'), ('ps', '--delimiter'), ('date', '--rfc-3339'), ('date', '--utc'),
                ('df', '--output'), ('df', '--libxo'), ('df', '--direct'), ('df', '--portability'),
                ('du', '--apparent-size'), ('du', '--max-depth'), ('du', '--libxo'), ('find', '--version'),
                ('wc', '--debug'), ('wc', '--total'), ('chmod', '--changes'), ('chmod', '--recursive'),
                ('chmod', '--reference'), ('kill', '--timeout'), ('kill', '--signal'), ('kill', '--queue'),
                ('uname', '--all-labeled'), ('uname', '--hardware-platform'), ('rsync', '--whole-file'),
                ('rsync', '--no-detach'), ('env', '--env0-from'), ('head', '--lines'),
                ('getopt', '--unknown'), ('getopt', '--longoptions'), ('nologin', '--command')]
    look = []
    for name, opt in EXAMPLES:
        if name not in recs:
            continue
        fams = [f for f in FAMS if f in recs[name] and recs[name][f].get('has_docs')]
        inx = [f for f in fams if opt in longs(recs[name][f], 'docs')]
        look.append({'program': name, 'option': opt, 'k': len(inx), 'n': len(fams), 'in': inx,
                     'absent': [f for f in fams if f not in inx]})
    agreement_out['examples_lookup'] = look
    n_docs_dist = collections.Counter()
    un5 = tot5 = 0
    for name in shared:
        fams = [f for f in FAMS if f in recs[name] and recs[name][f].get('has_docs')]
        n_docs_dist[len(fams)] += 1
        if len(fams) >= 5:
            sets = {f: longs(recs[name][f], 'docs') for f in fams}
            for o in set().union(*sets.values()):
                tot5 += 1
                if all(o in s for s in sets.values()):
                    un5 += 1
    agreement_out['docs_coverage'] = {
        'shared_names_by_n_doc_families': {str(k): v for k, v in sorted(n_docs_dist.items())},
        'names_with_zero_doc_families': n_docs_dist.get(0, 0),
        'pairs_with_n_ge5': tot5, 'unanimous_among_n_ge5': un5,
        'unanimous_share_n_ge5': round(un5 / tot5, 4) if tot5 else None}
    json.dump(agreement_out, open(os.path.join(DOCS, 'CONSENSUS-agreement.json'), 'w'), indent=1)
    print('jaccard docs pooled:')
    for k, v in sorted(jd['docs']['pooled'].items()):
        print('   ', k, v, 'mean', jd['docs']['mean_per_name'][k], 'n', jd['docs']['n_pairs'][k])

    # ---------------- 3. implementations
    impl = {'meta': {'report': '2-R29 cross-family consensus, section 3 (implementation identity)',
                     'class_rules': 'busybox: real_path/owner/text; uutils: rust-coreutils doc_dir; mawk/gawk: '
                                    'real_path basename; bsd: com.apple owner or BSD man text; gnu: GNU text markers'},
            'names': {}, 'split_names': [], 'class_counts': {}, 'within_vs_across': {}}
    per_name_classes = {}
    cls_counter = collections.Counter()
    cls_by_fam = collections.defaultdict(collections.Counter)
    for name in shared:
        parts = {}
        for f in FAMS:
            if f in recs[name]:
                c = impl_class(recs[name][f])
                cls_counter[c or 'unknown'] += 1
                cls_by_fam[f][c or 'unknown'] += 1
                if c:
                    parts[f] = c
        per_name_classes[name] = parts
        known = set(parts.values())
        if len(known) >= 2:
            impl['split_names'].append({'program': name, 'partition': parts})
    impl['class_counts'] = dict(cls_counter)
    impl['class_by_family'] = {f: dict(v) for f, v in cls_by_fam.items()}
    impl['n_shared'] = len(shared)
    impl['n_split'] = len(impl['split_names'])
    impl['n_split_core'] = sum(1 for x in impl['split_names'] if present[x['program']] >= 5)
    # pooled Jaccard same-class vs cross-class over docs
    si = su = ci = cu = 0
    n_same = n_cross = 0
    same_gnu_i = same_gnu_u = 0
    for name in shared:
        parts = per_name_classes[name]
        sets = {f: longs(recs[name][f], 'docs') for f in FAMS if f in recs[name] and recs[name][f].get('has_docs')}
        for a, b in itertools.combinations(set(w for w in sets if sets[w]), 2):
            A, B = sets[a], sets[b]
            i, u = len(A & B), len(A | B)
            if not u:
                continue
            ca, cb = parts.get(a), parts.get(b)
            if ca and cb and ca == cb:
                n_same += 1
                si += i; su += u
                if ca == 'gnu':
                    same_gnu_i += i; same_gnu_u += u
            elif ca and cb and ca != cb:
                n_cross += 1
                ci += i; cu += u
    impl['within_vs_across'] = {
        'same_class': {'pairs': n_same, 'pooled_jaccard': round(si / su, 4) if su else None},
        'cross_class': {'pairs': n_cross, 'pooled_jaccard': round(ci / cu, 4) if cu else None},
        'same_class_gnu': {'pooled_jaccard': round(same_gnu_i / same_gnu_u, 4) if same_gnu_u else None},
        'jaccard_docs_pooled': jd['docs']['pooled'],
    }
    # groups of split types
    split_types = collections.Counter()
    for x in impl['split_names']:
        cs = tuple(sorted(set(x['partition'].values())))
        split_types['+'.join(cs)] += 1
    impl['split_types'] = dict(sorted(split_types.items(), key=lambda y: -y[1]))
    # examples: pick iconic names
    impl['examples'] = [x for x in impl['split_names']
                        if x['program'] in ('ls', 'awk', 'tar', 'sed', 'grep', 'find', 'ps', 'cp', 'mv',
                                            'rm', 'sort', 'head', 'date', 'expr', 'tr', 'wc', 'diff', 'make',
                                            'bash', 'sh', 'vi', 'stat', 'xargs', 'df', 'du', 'echo')]
    # alias/multicall prevalence
    alias = collections.Counter()
    alias_names = set()
    for name in shared:
        for f in FAMS:
            if f in recs[name]:
                r = recs[name][f]
                if r.get('alias_of'):
                    alias[r['alias_of']] += 1
                    alias_names.add(name)
    impl['multicall'] = {'pairs_with_alias': sum(alias.values()), 'names': len(alias_names),
                         'top_targets': dict(alias.most_common(12))}
    json.dump(impl, open(os.path.join(DOCS, 'CONSENSUS-implementations.json'), 'w'), indent=1)
    print('impl: classes', dict(cls_counter), 'split', impl['n_split'], 'core split', impl['n_split_core'])
    print('   types', impl['split_types'])
    print('   within/across', impl['within_vs_across']['same_class'], impl['within_vs_across']['cross_class'],
          impl['within_vs_across']['same_class_gnu'])
    print('   multicall', impl['multicall']['pairs_with_alias'], impl['multicall']['names'], impl['multicall']['top_targets'])

    # ---------------- 4. predictive value
    pred = {'meta': {'report': '2-R29 cross-family consensus, section 4 (predictive value)',
                     'question': 'option documented in >=k OTHER families but not in family X docs: is it in X?'},
            'macos_strings': {}, 'completions': {}, 'linux_strings': {}, 'baselines': {}}
    # 4a. macOS strings truth
    mac = 'macos-27.3'
    tsv = set()
    with open(os.path.join(DOCS, 'CENSUS-strings-macos-candidates.tsv')) as fh:
        for line in fh:
            p, _, t = line.rstrip('\n').partition('\t')
            if t:
                tsv.add((p, t))
    smac = json.load(open(os.path.join(DOCS, 'CENSUS-strings-macos.json')))
    mac_rows = collections.defaultdict(lambda: {'cand': 0, 'hit': 0})
    detail = []
    mhits = []
    for name in shared:
        if mac not in recs[name]:
            continue
        m = recs[name][mac]
        mac_docs_raw = set(m.get('docs_long_raw') or [])
        mac_docs_all = set(m.get('docs_long') or [])
        others = [f for f in FAMS if f != mac and f in recs[name] and recs[name][f].get('has_docs')]
        counts = collections.Counter()
        for f in others:
            for o in longs(recs[name][f], 'docs'):
                counts[o] += 1
        # candidate options: consensus from other families, absent from macOS docs
        for kth in (1, 2, 3, 5):
            for o, c in counts.items():
                if c < kth:
                    continue
                if not STR_SHAPE.match(o):
                    continue
                if o in mac_docs_raw or o in mac_docs_all:
                    continue
                key = (kth, 'has_docs' if m.get('has_docs') else 'no_docs')
                mac_rows[key]['cand'] += 1
                hit = (name, o) in tsv
                if hit:
                    mac_rows[key]['hit'] += 1
                    if kth == 2 and len(mhits) < 30:
                        mhits.append({'program': name, 'option': o, 'k_other': c})
                if kth in (2, 3) and len(detail) < 400:
                    detail.append({'program': name, 'option': o, 'k_other': c,
                                   'mac_has_docs': bool(m.get('has_docs')), 'in_binary_tsv': hit})
    pred['macos_strings'] = {
        'truth': 'CENSUS-strings-macos-candidates.tsv: tokens found by `strings -a` in the shipped binary '
                 'and NOT in the program\'s raw docs regex set (2-R28; 27/30 = 90% true on manual review)',
        'rows': [{'k_other': k, 'mac_docs': sub, 'candidates': v['cand'], 'in_binary': v['hit'],
                  'rate': round(v['hit'] / v['cand'], 4) if v['cand'] else None,
                  'note': 'absent from TSV means not proven absent (strings regex recall < 1)'}
                 for (k, sub), v in sorted(mac_rows.items())],
    }
    # macOS baseline: documented names found in binary
    documented_pairs = 0
    doc_pairs_shape = 0
    doc_pairs_shape_norm = 0
    for name in shared:
        if mac not in recs[name]:
            continue
        pp = smac['per_program'].get(name)
        if not pp:
            continue
        documented_pairs += pp.get('documented', 0)
        doc_pairs_shape += sum(1 for o in (recs[name][mac].get('docs_long_raw') or []) if STR_SHAPE.match(o))
        doc_pairs_shape_norm += sum(1 for o in (recs[name][mac].get('docs_long') or []) if STR_SHAPE.match(o))
    pred['baselines']['macos_documented_name_in_binary'] = {
        'documented_pairs_found_in_binary': documented_pairs,
        'documented_long_names_shape': doc_pairs_shape,
        'documented_long_names_shape_roff_unescaped': doc_pairs_shape_norm,
        'rate': round(documented_pairs / doc_pairs_shape, 4) if doc_pairs_shape else None,
        'note': 'sum over shared-name macOS programs of per_program.documented / count of roff-raw long doc names '
                'of strings-regex shape; both are lower bounds from the same strings probe',
    }
    pred['macos_strings']['hits_sample'] = mhits
    # 4b. completions as weak truth, per family
    comp_out = {}
    for X in FAMS:
        cells = collections.defaultdict(lambda: {'cand': 0, 'hit': 0})
        for name in shared:
            if X not in recs[name]:
                continue
            r = recs[name][X]
            comp = longs(r, 'completions')
            if not comp:
                continue
            docsx = longs(r, 'docs')
            others = [f for f in FAMS if f != X and f in recs[name] and recs[name][f].get('has_docs')]
            counts = collections.Counter()
            for f in others:
                for o in longs(recs[name][f], 'docs'):
                    counts[o] += 1
            for kth in (1, 2, 3, 5):
                for o, c in counts.items():
                    if c < kth or o in docsx:
                        continue
                    cells[kth]['cand'] += 1
                    if o in comp:
                        cells[kth]['hit'] += 1
        comp_out[X] = {
            'rows': [{'k_other': k, 'candidates': v['cand'], 'in_completions': v['hit'],
                      'rate': round(v['hit'] / v['cand'], 4) if v['cand'] else None}
                     for k, v in sorted(cells.items())],
        }
        # baseline: P(name in completions | name in X docs), restricted to programs with completions
        b_docs = b_in = 0
        for name in shared:
            if X not in recs[name]:
                continue
            r = recs[name][X]
            comp = longs(r, 'completions')
            if not comp:
                continue
            docsx = longs(r, 'docs')
            b_docs += len(docsx)
            b_in += len(docsx & comp)
        comp_out[X]['baseline_doc_in_completions'] = {
            'docs_names': b_docs, 'also_in_completions': b_in,
            'rate': round(b_in / b_docs, 4) if b_docs else None}
        # also: share of X's completion-only names (extra) that have >=k other-family doc support
        sup = collections.Counter(); tot = 0
        for name in shared:
            if X not in recs[name]:
                continue
            r = recs[name][X]
            comp = longs(r, 'completions')
            docsx = longs(r, 'docs')
            extra = comp - docsx
            if not extra:
                continue
            others = [f for f in FAMS if f != X and f in recs[name] and recs[name][f].get('has_docs')]
            c2 = collections.Counter()
            for f in others:
                for o in longs(recs[name][f], 'docs'):
                    c2[o] += 1
            for o in extra:
                tot += 1
                for kth in (1, 2, 3, 5):
                    if c2[o] >= kth:
                        sup[kth] += 1
        comp_out[X]['completion_only_support'] = {
            'total': tot,
            'ge1': sup[1], 'ge2': sup[2], 'ge3': sup[3], 'ge5': sup[5],
            'share_ge2': round(sup[2] / tot, 4) if tot else None,
        }
    pred['completions'] = comp_out
    # 4c. Linux strings sample truth
    sl = json.load(open(os.path.join(DOCS, 'CENSUS-strings-linux.json')))
    linux_short = {'ubuntu': 'ubuntu-26.04', 'fedora': 'fedora-45', 'alpine': 'alpine-3.24'}
    for famkey in ('ubuntu', 'fedora', 'alpine'):
        fshort = linux_short[famkey]
        rows = collections.defaultdict(lambda: {'cand': 0, 'hit': 0})
        for prog, pp in sl[famkey]['per_program'].items():
            if prog not in recs or fshort not in recs[prog]:
                continue
            r = recs[prog][fshort]
            toks = set(pp.get('tokens_all') or [])
            if not toks or not pp.get('found'):
                continue
            docsx = longs(r, 'docs')
            others = [f for f in FAMS if f != famkey and f in recs[prog] and recs[prog][f].get('has_docs')]
            counts = collections.Counter()
            for f in others:
                for o in longs(recs[prog][f], 'docs'):
                    counts[o] += 1
            for kth in (1, 2, 3, 5):
                for o, c in counts.items():
                    if c < kth or o in docsx:
                        continue
                    key = (kth, 'multicall' if r.get('alias_of') else 'own')
                    rows[key]['cand'] += 1
                    if o in toks:
                        rows[key]['hit'] += 1
            # docs baseline on the sample
            ndoc = sum(1 for o in docsx if STR_SHAPE.match(o))
            nfound = len([o for o in docsx if o in toks])
            b = rows.setdefault('baseline', {'doc_names_shape': 0, 'documents_found': 0})
            b['doc_names_shape'] += ndoc
            b['documents_found'] += nfound
        out = []
        base = rows.pop('baseline', None)
        for (k, cls), v in sorted(rows.items()):
            out.append({'k_other': k, 'class': cls, 'candidates': v['cand'], 'in_binary': v['hit'],
                        'rate': round(v['hit'] / v['cand'], 4) if v['cand'] else None})
        pred['linux_strings'][famkey] = {
            'truth': 'CENSUS-strings-linux.json tokens_all for the 50-program stock-image sample',
            'rows': out,
            'baseline_docs': ({'doc_names_shape': base['doc_names_shape'],
                               'found': base['documents_found'],
                               'rate': round(base['documents_found'] / base['doc_names_shape'], 4)
                               if base and base['doc_names_shape'] else None} if base else None),
        }
    # pooled Linux strings truth for own (non-multicall) binaries
    pooled = collections.defaultdict(lambda: {'cand': 0, 'hit': 0})
    for famkey in ('ubuntu', 'fedora'):
        for r in pred['linux_strings'][famkey]['rows']:
            if r['class'] != 'own':
                continue
            for kth in (1, 2, 3, 5):
                if r['k_other'] == kth:
                    pooled[kth]['cand'] += r['candidates']
                    pooled[kth]['hit'] += r['in_binary']
    pred['linux_strings_pooled_own'] = [
        {'k_other': k, 'candidates': v['cand'], 'in_binary': v['hit'],
         'rate': round(v['hit'] / v['cand'], 4) if v['cand'] else None}
        for k, v in sorted(pooled.items())]
    pred['macos_strings']['detail_sample'] = detail[:80]

    # ---- 4d. same-implementation consensus pools (gnu/uutils treated as one class)
    def same_impl(a, b):
        if not a or not b:
            return False
        if a == b:
            return True
        return a in ('gnu', 'uutils') and b in ('gnu', 'uutils')

    def pool_for(name, X, include_same):
        others = [f for f in FAMS if f != X and f in recs[name] and recs[name][f].get('has_docs')]
        if include_same:
            cx = classes.get((name, X))
            others = [f for f in others if same_impl(cx, classes.get((name, f)))]
        return others

    def doc_counts(name, fams):
        c = collections.Counter()
        for f in fams:
            for o in longs(recs[name][f], 'docs'):
                c[o] += 1
        return c

    same_out = {'completions': {}, 'linux_strings': {}, 'macos_strings': {
        'note': 'no second bsd-class family exists, so the same-implementation pool is empty on macOS'}}
    for X in FAMS:
        cells = collections.defaultdict(lambda: {'cand': 0, 'hit': 0})
        for name in shared:
            if X not in recs[name]:
                continue
            r = recs[name][X]
            comp = longs(r, 'completions')
            if not comp:
                continue
            docsx = longs(r, 'docs')
            counts = doc_counts(name, pool_for(name, X, True))
            for kth in (1, 2, 3, 5):
                for o, c in counts.items():
                    if c < kth or o in docsx:
                        continue
                    cells[kth]['cand'] += 1
                    if o in comp:
                        cells[kth]['hit'] += 1
        same_out['completions'][X] = [
            {'k_other': k, 'candidates': v['cand'], 'in_completions': v['hit'],
             'rate': round(v['hit'] / v['cand'], 4) if v['cand'] else None}
            for k, v in sorted(cells.items())]
    for famkey in ('ubuntu', 'fedora', 'alpine'):
        fshort = linux_short[famkey]
        rows = collections.defaultdict(lambda: {'cand': 0, 'hit': 0})
        for prog, pp in sl[famkey]['per_program'].items():
            if prog not in recs or fshort not in recs[prog]:
                continue
            r = recs[prog][fshort]
            toks = set(pp.get('tokens_all') or [])
            if not toks or not pp.get('found'):
                continue
            docsx = longs(r, 'docs')
            counts = doc_counts(prog, pool_for(prog, fshort, True))
            for kth in (1, 2, 3, 5):
                for o, c in counts.items():
                    if c < kth or o in docsx:
                        continue
                    key = (kth, 'multicall' if r.get('alias_of') else 'own')
                    rows[key]['cand'] += 1
                    if o in toks:
                        rows[key]['hit'] += 1
        same_out['linux_strings'][famkey] = [
            {'k_other': k, 'class': cls, 'candidates': v['cand'], 'in_binary': v['hit'],
             'rate': round(v['hit'] / v['cand'], 4) if v['cand'] else None}
            for (k, cls), v in sorted(rows.items())]
    pred['same_implementation'] = same_out
    json.dump(pred, open(os.path.join(DOCS, 'CONSENSUS-predictive.json'), 'w'), indent=1)
    print('--- predictive macOS strings')
    for r in pred['macos_strings']['rows']:
        print('   k>=%d %s: %d/%d = %s' % (r['k_other'], r['mac_docs'], r['in_binary'], r['candidates'], r['rate']))
    print('   baseline documented:', pred['baselines']['macos_documented_name_in_binary'])
    print('--- predictive completions (k>=2)')
    for X, v in comp_out.items():
        rr = [r for r in v['rows'] if r['k_other'] == 2]
        print('   ', X, rr[0] if rr else None, v['completion_only_support'])
    print('--- linux strings')
    for X, v in pred['linux_strings'].items():
        print('   ', X, v['rows'], 'baseline', v['baseline_docs'])
    print('wrote JSONs')


if __name__ == '__main__':
    main()
