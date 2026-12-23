#!/usr/bin/env python3
"""Subcommand pass — write _snapshot.json counters and R-PROG-SUBCOMMANDS-<family>.md.

usage: subcommands_report.py <snapshot-dir> [--no-doc]
"""
import json, os, sys, datetime, collections

DOCDIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..',
                      '2-research', 'data', 'program-surface')


def main():
    snap = sys.argv[1].rstrip('/')
    write_doc = '--no-doc' not in sys.argv
    name = os.path.basename(snap)
    fam = name.split('-')[0]
    sub = os.path.join(snap, 'subcommands')
    stats = json.load(open(os.path.join(sub, 'probe_stats.json')))
    cand_stats = json.load(open(os.path.join(sub, 'stats.json')))
    recs = [json.loads(l) for l in open(os.path.join(sub, 'subcommands.jsonl'))]

    # candidate provenance: multicall applet runs vs command tables
    multicall_progs = set()
    cand_by_prog = collections.Counter()
    multicall_by_prog = collections.Counter()
    if os.path.exists(os.path.join(sub, 'candidates.tsv')):
        for line in open(os.path.join(sub, 'candidates.tsv')):
            p = line.rstrip('\n').split('\t')
            if len(p) < 2:
                continue
            prog, c, src = p[0], p[1], (p[2] if len(p) > 2 else '')
            cand_by_prog[prog] += 1
            if '+comma' in src:
                multicall_progs.add(prog)
                multicall_by_prog[prog] += 1

    nodes = collections.defaultdict(lambda: {'forms': 0, 'help': 0, 'depth2': 0, 'depth2_help': 0})
    d1_nodes = collections.defaultdict(set)
    d2_nodes = collections.defaultdict(set)
    fails = collections.Counter()
    empty_progs = collections.Counter()
    for r in recs:
        prog = r['program']
        if r['depth'] == 1:
            key = r['path'][0]
            d1_nodes[prog].add(key)
            n = nodes[prog]
            n['forms'] += 1
            if r['help_like']:
                n['help'] += 1
            if r['rc'] == 124:
                fails['timeout'] += 1
            if not r['bytes']:
                empty_progs[prog] += 1
        else:
            d2_nodes[prog].add(tuple(r['path']))
            n = nodes[prog]
            n['depth2'] += 1
            if r['help_like']:
                n['depth2_help'] += 1
    # a node counts as a help-like hit when any of its 4 forms is help-like
    hl_nodes1 = collections.defaultdict(set)
    hl_nodes2 = collections.defaultdict(set)
    for r in recs:
        if r['help_like']:
            if r['depth'] == 1:
                hl_nodes1[r['program']].add(r['path'][0])
            else:
                hl_nodes2[r['program']].add(tuple(r['path']))
    help_nodes = hl_nodes1
    help_nodes2 = hl_nodes2

    top = sorted(nodes.items(), key=lambda kv: (-len(d1_nodes[kv[0]]), kv[0]))[:10]
    top_rows = []
    for prog, n in top:
        top_rows.append((prog, len(d1_nodes[prog]), len(hl_nodes1[prog]), len(d2_nodes[prog]),
                         len(hl_nodes2[prog]), 'multicall' if prog in multicall_progs else ''))

    # programs whose candidates produced no help-like output at all
    nohit = sorted((p for p in d1_nodes if not hl_nodes1[p]), key=lambda p: -len(d1_nodes[p]))
    nohit_progs = [(p, len(d1_nodes[p])) for p in nohit]

    # image tag: env IMAGE (passed by run_subcommands.sh), else _image.txt, else placeholder
    image = os.environ.get('IMAGE', '')
    ip = os.path.join(snap, '_image.txt')
    if not image and os.path.exists(ip):
        for line in open(ip, encoding='utf-8', errors='replace'):
            m = __import__('re').search(r'^\s*\|?\s*image\b[^`|]*[`|]\s*([^`|\s]+)', line)
            if m:
                image = m.group(1)
                break
    if not image:
        image = '<image>'

    # ---- _snapshot.json ----
    sjp = os.path.join(snap, '_snapshot.json')
    sj = json.load(open(sjp))
    subsummary = {
        'candidates': cand_stats['candidates_total'],
        'programs_with_command_list': cand_stats['programs_with_candidates'],
        'programs_probed': stats['programs_probed'],
        'candidates_multicall': sum(multicall_by_prog.values()),
        'multicall_programs': sorted(multicall_progs),
        'nodes_depth1': stats['nodes_depth1'],
        'nodes_depth2': stats['nodes_depth2'],
        'probes_depth1': stats['probes_depth1'],
        'probes_depth2': stats['probes_depth2'],
        'probes_total': stats['records'],
        'help_like_depth1': stats['help_like_depth1'],
        'help_like_depth2': stats['help_like_depth2'],
        'nodes_depth1_help_like': stats['nodes_depth1_with_any_help_like'],
        'nodes_depth2_help_like': stats['nodes_depth2_with_any_help_like'],
        'depth2_candidates': stats['depth2_candidates'],
        'timeouts': stats['timeouts'],
        'empty_all_streams': stats['empty_all_streams'],
        'truncated': stats['truncated'],
        'probed_at': datetime.datetime.now(datetime.timezone.utc).strftime('%Y-%m-%dT%H:%M:%SZ'),
        'forms': ['--help', '-h', 'help <sub>', '<sub> help'],
        'record': 'subcommands/subcommands.jsonl',
    }
    sj['subcommands'] = subsummary
    with open(sjp, 'w', encoding='utf-8') as f:
        json.dump(sj, f, indent=1)

    if not write_doc:
        print(json.dumps(subsummary, indent=1))
        return

    # ---- R-PROG-SUBCOMMANDS-<family>.md ----
    lines = []
    A = lines.append
    A('# R-PROG-SUBCOMMANDS-%s — subcommand help pass (phase 2, %s)' % (fam, fam))
    A('')
    A('**Snapshot:** `data/programs/%s/` (git-ignored) · **Protocol:** `docs/3-implementation/22-program-surface-dataset-protocol.md` §4 step 4, §11 (subcommands: not capped)' % name)
    A('**Harness:** `docs/3-implementation/dataset-harness/{extract_subcommands.py, organize_subcommands.py, probe_subcommands.sh, run_subcommands.sh, subcommands_report.py}`')
    A('')
    A('```')
    A('sh docs/3-implementation/dataset-harness/run_subcommands.sh %s %s none data/programs/%s' % (
        fam, image, name))
    A('```')
    A('')
    A('Same image, same `prep-%s.sh` as the phase-1 harvest, fresh container (`sub-%s`), then the' % (fam, fam))
    A('in-container probe `probe_subcommands.sh` (1 s timeout, stdin `/dev/null`, `ulimit -f 512` = 256 KiB cap,')
    A('`LC_ALL` inherited, R-PROG-10 deny list on program **and** subcommand token, 6 parallel workers).')
    A('')
    A('## Method')
    A('')
    A('1. **Candidates (host)** — `extract_subcommands.py` parses the 10 captured program-level help outputs per')
    A('   program (protocol §4 step 4). Three tolerant sources: (a) command tables under a heading')
    A('   (`Commands:` / `Subcommands:` / `Most used commands:` / `Session Commands:` / `Built-in modules:` ... ;')
    A('   rows `name   description`, `name - description`, `name [args]  description`, `{a,b}  description`),')
    A('   (b) multicall applet runs under a `Currently defined functions:` heading (busybox / coreutils in a')
    A('   comma-separated block), (c) `{a|b|c}` alternations in a usage line. `help`, all-caps placeholders')
    A('   (`COMMAND`) and a placeholder stop list are excluded; `<a|b>` is not read as a command list (angle')
    A('   brackets are argument placeholders, e.g. `<device|image_file>` in ntfs-3g). Candidates are written per')
    A('   program to `programs/<name>/sub_candidates.json` and family-wide to `subcommands/candidates.tsv`')
    A('   (program, sub, source).')
    A('2. **Probe (container)** — every candidate, 4 forms: `<prog> <sub> --help`, `<prog> <sub> -h`,')
    A('   `<prog> help <sub>`, `<prog> <sub> help` → `programs/<name>/sub/<sub>/<fid>.{out,err,rc}` (rc file carries')
    A('   `"<exit> <argv>"`). No per-program cap: every candidate discovered is probed.')
    A('3. **Depth 2** — a depth-1 node is expanded when its own help output contains a command list with ≥2')
    A('   candidates (heading table or applet run); all of them are probed with the same 4 forms')
    A('   (`<prog> <sub> <sub2> --help`, `... -h`, `<prog> <sub> help <sub2>`, `<prog> <sub> <sub2> help`) and')
    A('   stored at `programs/<name>/sub/<sub>/<sub2>/<fid>.*`. Depth-2 candidates:')
    A('   `programs/<name>/sub_candidates_depth2.json`. Names that are already depth-1 siblings of the program')
    A('   are dropped (systemd tools reprint their whole help on any option, `busybox busybox --help` reprints the')
    A('   applet list — those are not sub-subcommand lists), so depth 2 only holds genuinely nested lists.')
    A('4. **Manifest** — `subcommands/subcommands.jsonl`: one line per probed form')
    A('   `{program, path:[sub(,sub2)], depth, form, argv, rc, bytes, sha256, text_file, stream, help_like, truncated}`.')
    A('   `help_like` is shape/stream based (usage line, ≥2 option lines, or commands/options vocabulary), not exit code.')
    A('')
    A('## Counts')
    A('')
    A('| metric | value |')
    A('|---|---|')
    A('| programs with a help capture | %d |' % cand_stats['programs_scanned'])
    A('| programs with a command list (candidates found) | %d |' % cand_stats['programs_with_candidates'])
    A('| candidate subcommands | %d |' % cand_stats['candidates_total'])
    A('| — from multicall applet runs (%s) | %d |' % (', '.join(sorted(multicall_progs)) or 'none', sum(multicall_by_prog.values())))
    A('| — from command tables / usage alternations | %d |' % (cand_stats['candidates_total'] - sum(multicall_by_prog.values())))
    A('| programs probed | %d |' % stats['programs_probed'])
    A('| depth-1 nodes probed | %d |' % stats['nodes_depth1'])
    A('| depth-1 probes (4 forms each) | %d |' % stats['probes_depth1'])
    A('| depth-2 nodes probed | %d |' % stats['nodes_depth2'])
    A('| depth-2 probes | %d |' % stats['probes_depth2'])
    A('| probes total | %d |' % stats['records'])
    A('| depth-1 nodes with a help-like hit (≥1 of 4 forms) | %d |' % stats['nodes_depth1_with_any_help_like'])
    A('| depth-2 nodes with a help-like hit | %d |' % stats['nodes_depth2_with_any_help_like'])
    A('| help-like probes (form level) | %d / %d |' % (stats['help_like_depth1'], stats['help_like_depth2']))
    A('| depth-1 nodes that expanded to a depth-2 list | %d |' % stats['depth2_nodes_with_candidates'])
    A('| depth-2 candidates probed | %d |' % (stats['probes_depth2'] // 4))
    A('| timeouts (rc 124) | %d |' % stats['timeouts'])
    A('| probes empty on both streams | %d |' % stats['empty_all_streams'])
    A('| probes truncated at 256 KiB | %d |' % stats['truncated'])
    A('')
    A('## Top programs by probed subcommand nodes')
    A('')
    A('| program | depth-1 nodes | nodes with help-like output | depth-2 nodes | depth-2 nodes with help-like output | kind |')
    A('|---|---|---|---|---|---|')
    for prog, nd, hp, d2n, d2h, kind in top_rows:
        A('| `%s` | %d | %d | %d | %d | %s |' % (prog, nd, hp, d2n, d2h, kind))
    A('')
    A('All programs with a command list (depth-1 nodes probed / nodes with help-like output):')
    A('')
    A(', '.join('`%s` %d/%d' % (p, len(d1_nodes[p]), len(hl_nodes1[p]))
               for p in sorted(d1_nodes, key=lambda p: (-len(d1_nodes[p]), p))))
    A('')
    A('## Failures and caveats')
    A('')
    A('- Deny-listed programs (R-PROG-10) are never executed, so their subcommands are not probed: `%s`' % ', '.join(
        x for x in ['apt-get', 'apt', 'dnf', 'yum', 'zypper', 'pacman', 'apk', 'emerge', 'systemctl', 'crontab',
                    'useradd', 'passwd', 'su', 'sudo', 'chmod', 'chown', 'mount', 'umount', 'modprobe', 'sysctl']))
    A('  and their subcommands. This is the security contract, not an extraction miss; package-manager subcommand')
    A('  help (apt, apk, pacman, zypper, dnf, emerge are deny-listed; `dnf5`/`microdnf` are not and were probed)')
    A('  is therefore thin by design. The subcommand pass extends the list with two multicall applets that signal')
    A('  processes and are safe to skip: `killall5` and `linuxrc` (busybox init alias — `busybox linuxrc -h`')
    A('  halted the probe shell in the first Ubuntu run; the probe checks the deny list on the subcommand token too).')
    A('- %d programs had candidates but **no** help-like output on any of the 4 forms: %s.' % (
        len(nohit_progs), ', '.join('`%s` (%d)' % (p, n) for p, n in nohit_progs[:25]) or 'none'))
    A('- Timeouts (rc 124): %d probes; empty on both streams: %d probes.' % (stats['timeouts'], stats['empty_all_streams']))
    A('- Multicall programs (`busybox`, `coreutils`) contribute applet names parsed from the comma-separated')
    A('  `Currently defined functions:` block; `busybox <applet> --help` is applet help, not a subcommand tree,')
    A('  and is reported as `multicall` above so it can be excluded from subcommand statistics.')
    A('- Depth-2 expansion is gated on a visible list (≥2 candidates in a command table); tools that accept a')
    A('  depth-2 subcommand without printing a list are not discovered beyond depth 1.')
    A('- Extraction is heuristic (help text has no schema): names on the placeholder stop list (`usage`,')
    A('  `options`, `command`, `file`, `args`, ...) and `help` (already a program-level form) are excluded;')
    A('  `version`, `list`, `status`, `info` are kept because they are real subcommands in these tools.')
    A('- Probes execute the program inside a throwaway container only; nothing here ran on the host.')
    A('')
    A('## Files')
    A('')
    A('- `subcommands/subcommands.jsonl` — manifest, one line per probed form')
    A('- `subcommands/candidates.tsv`, `subcommands/stats.json` — candidates + extraction counts')
    A('- `subcommands/tasks_depth1.tsv`, `subcommands/tasks_depth2.tsv` — probe task lists')
    A('- `subcommands/probe_stats.json` — counters above')
    A('- `programs/<name>/sub_candidates.json`, `programs/<name>/sub_candidates_depth2.json`')
    A('- `programs/<name>/sub/<sub>[/<sub2>]/<fid>.{out,err,rc}` — captured help text')
    A('')
    doc = os.path.join(DOCDIR, 'R-PROG-SUBCOMMANDS-%s.md' % fam)
    with open(doc, 'w', encoding='utf-8') as f:
        f.write('\n'.join(lines) + '\n')
    print('wrote', doc)
    print(json.dumps(subsummary, indent=1))


if __name__ == '__main__':
    main()
