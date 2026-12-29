#!/usr/bin/env python3
"""Build the human reading edition (docs/design) from the implementation spec chunks."""
import json, re, shutil
from pathlib import Path
from common import ROOT, DOCS, SPEC, SECTIONS

DESIGN = DOCS / 'design'
AREAS = {
    '00-overview': {'title': 'Overview', 'chapters': ['1', '2', '3', '4', '5'], 'annexes': [], 'head': True},
    '01-foundations': {'title': 'Foundations and architecture', 'chapters': ['6', '9', '17', '18', '29'], 'annexes': ['D', 'K']},
    '02-graph-and-data': {'title': 'The graph, planes and the knowledge root', 'chapters': ['7', '10', '11', '12', '13', '32', '33', '34'], 'annexes': ['L', 'U', 'V']},
    '03-language-and-workspace': {'title': 'The language, intent and the workspace', 'chapters': ['8', '14', '15', '16', '20', '21', '22', '23'], 'annexes': ['S']},
    '04-knowledge-models-learning': {'title': 'Recall, models, learning, prompts, profiles', 'chapters': ['25', '26', '27', '28', '30', '31', '35', '36'], 'annexes': ['N', 'O', 'P', 'Q', 'R', 'T']},
    '05-operations-and-engineering': {'title': 'Security, writes, budgets and testing', 'chapters': ['19', '24'], 'annexes': ['C', 'H', 'I', 'J', 'M']},
    'annexes': {'title': 'Annexes — glossary, requirements, decisions, questions, traceability', 'chapters': [], 'annexes': ['A', 'B', 'E', 'F', 'G']},
}

mf = json.loads((SPEC / 'manifest.json').read_text())
secs = mf['sections']


def addr_letter(a):
    return a.split('.')[0]


for name, cfg in AREAS.items():
    d = DESIGN / name
    d.mkdir(parents=True, exist_ok=True)
    parts = []
    parts.append(f"# {cfg['title']}\n\n*Reading edition — generated from `docs/implementation/spec/` by `tools/docs/build_design.py`. The normative source is the implementation spec; this is the same text grouped for a reader.*\n")
    if cfg.get('head'):
        for h in ('00-front.md', '00-contents.md', '00-briefs.md'):
            parts.append((SECTIONS / h).read_text().rstrip())
    for ch in cfg['chapters']:
        for s in secs:
            a = s['addr']
            if a == ch or a.startswith(ch + '.'):
                parts.append((SECTIONS / s['file']).read_text().rstrip())
    for L in cfg['annexes']:
        for s in secs:
            if addr_letter(s['addr']) == L:
                if s['addr'] == L + '.0':
                    parts.append((SECTIONS / s['file']).read_text().rstrip())
                else:
                    parts.append((SECTIONS / s['file']).read_text().rstrip())
    (d / 'specification.md').write_text('\n\n'.join(parts) + '\n')
    print(name, len('\n'.join(parts)))

# research copies + index
src = DOCS / 'archive' / '2-research'
if not src.exists():
    src = DOCS / '2-research'
rd = DESIGN / 'research'
rd.mkdir(parents=True, exist_ok=True)
if src.exists():
    for f in sorted(src.glob('*.md')):
        if f.name.startswith('2-R') and not (rd / f.name).exists():
            shutil.copy2(f, rd / f.name)
rows = []
for f in sorted(rd.glob('*.md')):
    if f.name == 'INDEX.md':
        continue
    txt = f.read_text(errors='ignore')
    m = re.search(r'^#\s*(.+)$', txt, re.M)
    title = m.group(1).strip() if m else f.stem
    num = re.match(r'2-R(\d+)', f.name)
    rows.append((int(num.group(1)) if num else 0, f.name, title))
rows.sort()
idx = ['# Research — index of the dives (2-R1 … )\n', 'The reports are copied here from the pre-reorg `docs/2-research/` (plus the new rounds). Each is a working record of a research round; the normative outcomes live in the spec and the records.\n', '| # | Report | Title |', '|---|---|---|']
for n, fn, title in rows:
    idx.append(f'| {n} | `{fn}` | {title[:110]} |')
(rd / 'INDEX.md').write_text('\n'.join(idx) + '\n')
print('research', len(rows))

# top-level design README if absent
readme = DESIGN / 'README.md'
if not readme.exists():
    readme.write_text('''# docs/design — the human reading edition

Everything a person needs to understand codex-engine: the specification grouped into five areas
(+ the annexes), the research that justifies it, and the overview.

- `00-overview/` — what the project is, why, the goals, the core ideas (chapters 1–5), the contents.
- `01-foundations/` — architecture, coherence, interfaces, service attachment, implementation notes.
- `02-graph-and-data/` — the data model: domains, planes, toolchains, the program surface, the knowledge root, capability accounting.
- `03-language-and-workspace/` — the language, intent, execution contract, the execution chain, the TUI, sessions, the agent surface.
- `04-knowledge-models-learning/` — recall, semantics/models, chains, scheduling, models & assets, learning, prompt synthesis, profiles.
- `05-operations-and-engineering/` — security, the write path, non-functional requirements, budgets, testing.
- `annexes/` — glossary, requirements, decisions, open questions, traceability.
- `research/` — the deep dives (2-R reports), with an index.

Each area has a `README.md` (a short tour), a `specification.md` (the reading text, generated from
`docs/implementation/spec/`), and a `research.md` (which dives belong here).

The normative source is `docs/implementation/`; this folder is generated from it and only the
`README.md` tours are hand-written. Pre-reorg material is in `docs/archive/`.
''')
print('done')
