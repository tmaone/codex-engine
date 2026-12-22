#!/usr/bin/env python3
"""P2 — deterministic 200-prompt dataset for the schema-validity experiment.

Seeded (random.Random(20261222)); no network, no model. Emits P2-dataset.jsonl:
  {"id": "P2-001", "template": "T1", "prompt": "...", "gold": {slot: value or null}}

Fixed slot schema (8 named slots):
  intent      enum: enumerate|move|copy|transform|trash|verify|import|install
  source      one of 8 directory paths
  destination one of 6 directory paths, or null
  pattern     one of 8 glob patterns
  mode        enum: dry-run|apply|check   (the flag/sampling-free execution mode)
  ckey        enum: by|chunk|format|since|until, or null   (scope/constraint kind)
  cvalue      string paired with ckey, or null
  limit       integer, or null  (max number of files; only some templates)

Usage: python3 P2-dataset.py [out.jsonl]
"""
import json
import random
import sys

SEED = 20261222
N = 200

SOURCES = ["~/Downloads", "~/Documents/notes", "~/Pictures/2026", "~/Projects/codex-engine",
           "~/Music", "~/Desktop/inbox", "~/Videos/raw", "~/Documents/reports"]
DESTINATIONS = ["~/Archive", "~/Backup/2026", "~/Documents/sorted", "~/Pictures/tagged",
                "~/Projects/attic", "~/Music/library"]
PATTERNS = ["*.pdf", "*.jpg", "*.log", "*.tmp", "*.md", "*.csv", "*.png", "*.zip"]
MODES = [("dry-run", "Dry run only."), ("apply", "Apply the changes."),
         ("check", "Check only, do not modify anything.")]
LIMITS = [10, 25, 50, 100]

# (ckey, cvalue, surface phrase)
CONSTRAINTS = [
    ("by", "month", "sorted by month"), ("by", "size", "sorted by size"), ("by", "name", "sorted by name"),
    ("chunk", "25", "in chunks of 25"), ("chunk", "50", "in chunks of 50"), ("chunk", "100", "in chunks of 100"),
    ("format", "csv", "converted to csv"), ("format", "markdown", "rendered as markdown"),
    ("format", "json", "emitted as json"),
    ("since", "2026-01-01", "changed since 2026-01-01"), ("since", "2026-06-01", "changed since 2026-06-01"),
    ("since", "2026-09-01", "changed since 2026-09-01"),
    ("until", "2026-03-31", "changed until 2026-03-31"), ("until", "2026-09-30", "changed until 2026-09-30"),
    ("until", "2026-12-31", "changed until 2026-12-31"),
]
BY = {k: p for k, v, p in [(c[0], c[1], c[2]) for c in CONSTRAINTS]}
C_BY = [c for c in CONSTRAINTS if c[0] == "by"]
C_CHUNK = [c for c in CONSTRAINTS if c[0] == "chunk"]
C_FORMAT = [c for c in CONSTRAINTS if c[0] == "format"]
C_SINCE = [c for c in CONSTRAINTS if c[0] == "since"]
C_UNTIL = [c for c in CONSTRAINTS if c[0] == "until"]

# Each template fixes the intent; slots drawn per instance.
# cls: which constraint groups are legal; dest: needs destination; limit: may carry a limit.
TEMPLATES = [
    ("T1", "move", True, [C_BY, C_CHUNK], True,
     "Move every {pattern} in {source} into {destination}, {cons}. {mode} {limit}"),
    ("T2", "copy", True, [C_BY, C_CHUNK, C_FORMAT], True,
     "Copy all {pattern} files from {source} to {destination} {cons}. {mode} {limit}"),
    ("T3", "trash", False, [C_SINCE, C_UNTIL], True,
     "Trash the {pattern} files in {source} {cons}. {mode} {limit}"),
    ("T4", "enumerate", False, [], True,
     "List every {pattern} file in {source}. {mode} {limit}"),
    ("T5", "verify", False, [C_SINCE, C_UNTIL], False,
     "Verify that {source} has no {pattern} files {cons}. {mode}"),
    ("T6", "transform", True, [C_FORMAT, C_BY], True,
     "Transform every {pattern} in {source} into {destination} {cons}. {mode} {limit}"),
    ("T7", "import", True, [], False,
     "Import the {pattern} archive from {source} into {destination}. {mode}"),
    ("T8", "install", False, [C_FORMAT], False,
     "Install the package listed in {source} {cons}. {mode}"),
    ("T9", "move", True, [C_BY], True,
     "Organize {source}: move every {pattern} into {destination}, {cons}. {mode} {limit}"),
    ("T10", "move", True, [C_SINCE, C_UNTIL], False,
     "Archive every {pattern} file in {source} {cons} into {destination}. {mode}"),
    ("T11", "enumerate", False, [C_SINCE], False,
     "Count the {pattern} files in {source} {cons}. {mode}"),
    ("T12", "verify", False, [], False,
     "Find duplicate {pattern} files under {source}. {mode}"),
    ("T13", "trash", False, [C_SINCE, C_UNTIL], True,
     "Purge the {pattern} cache from {source} {cons}. {mode} {limit}"),
    ("T14", "copy", True, [C_BY], True,
     "Sync every {pattern} from {source} to {destination}, {cons}. {mode} {limit}"),
    ("T15", "enumerate", False, [C_FORMAT], True,
     "Export the {pattern} listing of {source} {cons}. {mode} {limit}"),
    ("T16", "import", True, [C_BY, C_UNTIL], False,
     "Restore the {pattern} files from {destination} into {source} {cons}. {mode}"),
]


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "P2-dataset.jsonl"
    rng = random.Random(SEED)
    seen = set()
    rows = []
    # Round-robin over templates so the 200 = 12.5 instances per template on average.
    order = []
    while len(order) < N:
        block = [t[0] for t in TEMPLATES]
        rng.shuffle(block)
        order.extend(block)
    order = order[:N]

    tmap = {t[0]: t for t in TEMPLATES}
    i = 0
    while len(rows) < N:
        tid = order[i % N]
        i += 1
        _, intent, needs_dest, cgroups, may_limit, fmt = tmap[tid]
        for _attempt in range(20):
            source = rng.choice(SOURCES)
            destination = rng.choice(DESTINATIONS) if needs_dest else None
            pattern = rng.choice(PATTERNS)
            mode, mode_phrase = rng.choice(MODES)
            if cgroups:
                group = rng.choice(cgroups)
                ckey, cvalue, cons = rng.choice(group)
            else:
                ckey, cvalue, cons = None, None, ""
            limit = rng.choice(LIMITS) if (may_limit and ckey != "chunk" and rng.random() < 0.4) else None
            limit_phrase = f"Limit to at most {limit} files. " if limit else ""
            # limit phrase precedes the mode sentence so the text never starts a sentence lowercase
            fmt_ = fmt.replace("{mode} {limit}", "{limit}{mode}")
            prompt = fmt_.format(source=source, destination=destination, pattern=pattern,
                                 cons=cons, mode=mode_phrase, limit=limit_phrase)
            prompt = " ".join(prompt.split()).replace(" .", ".")
            if prompt in seen:
                continue
            seen.add(prompt)
            rows.append({
                "id": f"P2-{len(rows)+1:03d}",
                "template": tid,
                "prompt": prompt,
                "gold": {
                    "intent": intent,
                    "source": source,
                    "destination": destination,
                    "pattern": pattern,
                    "mode": mode,
                    "ckey": ckey,
                    "cvalue": cvalue,
                    "limit": limit,
                },
            })
            break

    with open(out, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")

    # summary
    from collections import Counter
    summary = {
        "seed": SEED,
        "n": len(rows),
        "templates": dict(sorted(Counter(r["template"] for r in rows).items())),
        "intent": dict(sorted(Counter(r["gold"]["intent"] for r in rows).items())),
        "mode": dict(sorted(Counter(r["gold"]["mode"] for r in rows).items())),
        "ckey": dict(sorted((str(k), v) for k, v in Counter(r["gold"]["ckey"] for r in rows).items())),
        "with_limit": sum(1 for r in rows if r["gold"]["limit"] is not None),
        "with_destination": sum(1 for r in rows if r["gold"]["destination"] is not None),
        "unique_prompts": len({r["prompt"] for r in rows}),
    }
    print(json.dumps(summary, indent=1))


if __name__ == "__main__":
    main()
