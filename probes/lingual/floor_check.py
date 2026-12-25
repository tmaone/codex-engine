import json, glob, os, re, sys
sys.path.insert(0, 'probes/lingual')
import audit as A


def words(t):
    return A.words(t)


out = {"option": {"n": 0, "min": 0, "floor_plus_aspects": 0, "src": 0},
       "option_value": {"n": 0, "min": 0},
       "env": {"n": 0, "min": 0, "aspects3": 0, "all5": 0},
       "config": {"n": 0, "min": 0, "aspects2": 0},
       "description": {"n": 0, "min40": 0},
       "outcome": {"n": 0, "template": 0},
       "label_placeholder": 0, "label_n": 0}
TEMPLATE = "No exit-status section is documented; exit behaviour is not asserted."

for path in glob.glob('data/cards/*/*/card.json'):
    c = json.load(open(path))
    d = (c.get('description', {}).get('value', {}) or {}).get('text', '')
    out["description"]["n"] += 1
    if words(d) >= 40:
        out["description"]["min40"] += 1
    oc = (c.get('outcome', {}).get('value', {}) or {}).get('text', '')
    out["outcome"]["n"] += 1
    if TEMPLATE in oc:
        out["outcome"]["template"] += 1
    for o in (c.get('options', {}).get('value') or []):
        t = o.get('description') or ''
        w = words(t)
        out["option"]["n"] += 1
        out["label_n"] += 1
        if (o.get('label_basis') or '').startswith('short-placeholder'):
            out["label_placeholder"] += 1
        if w >= 6:
            out["option"]["min"] += 1
        if w >= 6 and A.starts_with_verb(t) and A.LITERAL.search(t):
            out["option"]["floor_plus_aspects"] += 1
        if (o.get('arity') or 'nullary') != 'nullary' and isinstance(o.get('value'), dict):
            out["option_value"]["n"] += 1
            if words(o['value'].get('description') or '') >= 4:
                out["option_value"]["min"] += 1
    for e in (c.get('env_vars', {}).get('value') or []):
        t = e.get('description') or ''
        out["env"]["n"] += 1
        if words(t) >= 6:
            out["env"]["min"] += 1
        a = sum([bool(A.ENV_EFFECT.search(t)), bool(A.ENV_TYPE.search(t)) or e.get('kind') not in (None, 'string'),
                 e.get('default') not in (None, '', []) or bool(A.DEFAULT.search(t)), bool(A.PRECEDENCE.search(t))])
        if a >= 3:
            out["env"]["aspects3"] += 1
        if a >= 4:
            out["env"]["all5"] += 1
    for g in (c.get('config_files', {}).get('value') or []):
        t = g.get('description') or ''
        out["config"]["n"] += 1
        if words(t) >= 5:
            out["config"]["min"] += 1
        if words(t) >= 5 and A.CONFIG_WHAT_READ.search(t) and (g.get('format') or A.CONFIG_FORMAT.search(t)):
            out["config"]["aspects2"] += 1

print(json.dumps(out, indent=1))
json.dump(out, open('/Users/mds/.hermes/cache/scratch/lingual/floor_check.json', 'w'), indent=1)
