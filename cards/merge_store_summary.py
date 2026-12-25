"""Merge two passes of cards/build_cards.py into one store summary (2-R48: the development cards
were built in two passes — the 7 families that finished first, then nixos with --reuse-index —
so the corpus-level JSONs are combined here)."""
import json, os, shutil, sys

STORE = '/Users/mds/codex-engine/data/cards-development'
P1 = '/Users/mds/.hermes/cache/scratch/cards_part1'


def load(p):
    return json.load(open(p)) if os.path.exists(p) else None


def main():
    if not os.path.exists(os.path.join(P1, '_manifest.json')):
        print('no part1 snapshot; nothing to merge'); return
    m1 = load(os.path.join(P1, '_manifest.json'))
    m2 = load(os.path.join(STORE, '_manifest.json'))
    s1 = load(os.path.join(P1, '_build_stats.json')) or []
    s2 = load(os.path.join(STORE, '_build_stats.json')) or []
    g1 = load(os.path.join(P1, '_gates.json')) or {}
    g2 = load(os.path.join(STORE, '_gates.json')) or {}

    def union(a, b):
        out = list(a)
        for x in b:
            if x not in out:
                out.append(x)
        return out

    m = dict(m2)
    m['snapshots'] = union(m1['snapshots'], m2['snapshots'])
    m['families'] = union(m1['families'], m2['families'])
    m['names'] = sorted(set(m1['names']) | set(m2['names']))
    m['n_names'] = len(m['names'])
    m['per_family'] = {**m1['per_family'], **m2['per_family']}
    m['cards'] = sum(m['per_family'].values())
    m['quarantined'] = m1.get('quarantined', 0) + m2.get('quarantined', 0)
    m['card_errors'] = m1.get('card_errors', 0) + m2.get('card_errors', 0)
    v = {"valid": m1['validation']['valid'] + m2['validation']['valid'],
         "invalid": m1['validation']['invalid'] + m2['validation']['invalid'],
         "errors_sample": (m1['validation']['errors_sample'] + m2['validation']['errors_sample'])[:20]}
    m['validation'] = v
    m['wall_seconds'] = round(m1.get('wall_seconds', 0) + m2.get('wall_seconds', 0), 2)
    m['merged_from'] = ['7-family pass', 'nixos pass (--reuse-index, 7-family index)']
    json.dump(m, open(os.path.join(STORE, '_manifest.json'), 'w'), ensure_ascii=False)
    json.dump(s1 + s2, open(os.path.join(STORE, '_build_stats.json'), 'w'), ensure_ascii=False)
    g = {"by_snapshot": {**g1.get('by_snapshot', {}), **g2.get('by_snapshot', {})},
         "validation": v, "built_at": m2.get('built_at')}
    json.dump(g, open(os.path.join(STORE, '_gates.json'), 'w'), ensure_ascii=False, indent=1)
    print(json.dumps({"snapshots": m['snapshots'], "cards": m['cards'], "names": m['n_names'],
                      "stats_rows": len(s1) + len(s2), "validation": v}, indent=1))


if __name__ == '__main__':
    main()
