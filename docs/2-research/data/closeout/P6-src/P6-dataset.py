#!/usr/bin/env python3
"""P6 dataset builder — P2-style IntentFrame training set (P2-src/P2-dataset.py generator,
same vocabulary and templates, different seed) + the frozen P2 200-prompt eval set.

The generator body is copied verbatim from docs/2-research/data/closeout/P2-src/P2-dataset.py
(SEED 20261222, N 200) with two changes only:
  * seed and row count are CLI arguments (--seed, --n) so a different draw of the same
    distribution can be made for training;
  * output is written as mlx-lm chat rows (messages: system/user/assistant) and as
    prompt+gold eval rows.

Held-out discipline: the 200 prompts of P2-dataset.jsonl (seed 20261222) are the eval set.
Any generated training/validation row whose prompt string is byte-identical to one of those
200 is dropped, so train/valid share no prompt string with the eval set.

Writes into --outdir:
  train.jsonl  (default 1500 chat rows)   valid.jsonl (150 chat rows)
  eval.json    (200 rows: {id, template, prompt, gold})
  manifest.json
"""
import argparse
import json
import random
from collections import Counter
from pathlib import Path

SOURCES = ["~/Downloads", "~/Documents/notes", "~/Pictures/2026", "~/Projects/codex-engine",
           "~/Music", "~/Desktop/inbox", "~/Videos/raw", "~/Documents/reports"]
DESTINATIONS = ["~/Archive", "~/Backup/2026", "~/Documents/sorted", "~/Pictures/tagged",
                "~/Projects/attic", "~/Music/library"]
PATTERNS = ["*.pdf", "*.jpg", "*.log", "*.tmp", "*.md", "*.csv", "*.png", "*.zip"]
MODES = [("dry-run", "Dry run only."), ("apply", "Apply the changes."),
         ("check", "Check only, do not modify anything.")]
LIMITS = [10, 25, 50, 100]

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
C_BY = [c for c in CONSTRAINTS if c[0] == "by"]
C_CHUNK = [c for c in CONSTRAINTS if c[0] == "chunk"]
C_FORMAT = [c for c in CONSTRAINTS if c[0] == "format"]
C_SINCE = [c for c in CONSTRAINTS if c[0] == "since"]
C_UNTIL = [c for c in CONSTRAINTS if c[0] == "until"]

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

SYSTEM = (
    "Translate the file-operation request into one FileTask JSON object; reply with JSON only.\n"
    "Schema: {\"intent\":\"enumerate|move|copy|transform|trash|verify|import|install\","
    "\"source\":string,\"destination\":string|null,\"pattern\":string,"
    "\"mode\":\"dry-run|apply|check\",\"ckey\":\"by|chunk|format|since|until\"|null,"
    "\"cvalue\":string|null,\"limit\":integer|null}\n"
    "source = directory read from; destination = directory written, moved, copied, transformed, "
    "imported or archived into (null if none); in a Restore request source is restored into and "
    "destination is restored from. pattern = glob. mode: \"Dry run only.\" -> dry-run, "
    "\"Check only, do not modify anything.\" -> check, otherwise apply. constraint phrase: "
    "\"sorted by X\" -> by/X; \"in chunks of N\" -> chunk/N; \"converted to X\", \"rendered as X\" "
    "or \"emitted as X\" -> format/X; \"changed since D\" -> since/D; \"changed until D\" -> "
    "until/D; no phrase -> null/null. limit = N in \"Limit to at most N files.\", else null."
)


def draw(rng, tmap, order, n, seen):
    rows = []
    i = 0
    while len(rows) < n:
        tid = order[i % len(order)]
        i += 1
        _, intent, needs_dest, cgroups, may_limit, fmt = tmap[tid]
        for _attempt in range(50):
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
            fmt_ = fmt.replace("{mode} {limit}", "{limit}{mode}")
            prompt = fmt_.format(source=source, destination=destination, pattern=pattern,
                                 cons=cons, mode=mode_phrase, limit=limit_phrase)
            prompt = " ".join(prompt.split()).replace(" .", ".")
            if prompt in seen:
                continue
            seen.add(prompt)
            rows.append({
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
    return rows


def chat_row(prompt, gold):
    return {"messages": [
        {"role": "system", "content": SYSTEM},
        {"role": "user", "content": prompt},
        {"role": "assistant", "content": json.dumps(gold, separators=(",", ":"), ensure_ascii=False)},
    ]}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--seed", type=int, default=77112231)
    ap.add_argument("--n-train", type=int, default=1500)
    ap.add_argument("--n-valid", type=int, default=150)
    ap.add_argument("--eval", required=True, help="frozen P2-dataset.jsonl (200 prompts)")
    ap.add_argument("--outdir", required=True)
    a = ap.parse_args()

    out = Path(a.outdir)
    out.mkdir(parents=True, exist_ok=True)
    eval_rows = [json.loads(l) for l in open(a.eval, encoding="utf-8")]
    eval_prompts = {r["prompt"] for r in eval_rows}
    assert len(eval_rows) == 200 and len(eval_prompts) == 200, (len(eval_rows), len(eval_prompts))

    rng = random.Random(a.seed)
    order = []
    while len(order) < a.n_train + a.n_valid + 200:
        block = [t[0] for t in TEMPLATES]
        rng.shuffle(block)
        order.extend(block)
    tmap = {t[0]: t for t in TEMPLATES}
    seen = set(eval_prompts)
    rows = draw(rng, tmap, order, a.n_train + a.n_valid + 300, seen)
    rows = rows[: a.n_train + a.n_valid]
    train, valid = rows[: a.n_train], rows[a.n_train:]

    with open(out / "train.jsonl", "w", encoding="utf-8") as f:
        for r in train:
            f.write(json.dumps(chat_row(r["prompt"], r["gold"]), ensure_ascii=False) + "\n")
    with open(out / "valid.jsonl", "w", encoding="utf-8") as f:
        for r in valid:
            f.write(json.dumps(chat_row(r["prompt"], r["gold"]), ensure_ascii=False) + "\n")
    with open(out / "eval.json", "w", encoding="utf-8") as f:
        for r in eval_rows:
            f.write(json.dumps({"id": r["id"], "template": r["template"],
                                "prompt": r["prompt"], "gold": r["gold"]}, ensure_ascii=False) + "\n")

    def summ(rs):
        return {"n": len(rs), "templates": dict(sorted(Counter(r["template"] for r in rs).items())),
                "intent": dict(sorted(Counter(r["gold"]["intent"] for r in rs).items()))}

    manifest = {
        "seed": a.seed, "source_generator": "P2-src/P2-dataset.py (copied, seed/N parameterized)",
        "eval_set": a.eval, "n_eval": len(eval_rows),
        "train": summ(train), "valid": summ(valid),
        "overlap_prompt_strings_train_eval": len({r["prompt"] for r in train} & eval_prompts),
        "overlap_prompt_strings_valid_eval": len({r["prompt"] for r in valid} & eval_prompts),
        "overlap_train_valid": len({r["prompt"] for r in train} & {r["prompt"] for r in valid}),
        "system_prompt": SYSTEM,
        "template_note": "T7/T8 text contains no {pattern}; gold pattern is drawn independently "
                         "(unobservable slot, ceiling 200-(#T7+#T8))/200 on exact match)",
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=1))
    print(json.dumps(manifest, indent=1))


if __name__ == "__main__":
    main()
