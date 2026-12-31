#!/usr/bin/env python3
"""Run the codex-proficiency gate (D270; GATE.md).

    python3 eval/coding/run.py --model stub --json
    python3 eval/coding/run.py --model stub-bad --json
    python3 eval/coding/run.py --model <id> --transcripts <ts.jsonl> --json

`stub` and `stub-bad` are the scripted answerers (`stub.py`); any other model id needs transcripts
produced by a runner — without them the run is a typed `E_MODEL_UNAVAILABLE` (exit 2), because
nothing is scored from an absent run. Exit 0 = gate pass, 1 = gate fail, 2 = unusable.

The record is the gate's score record (schema `codex-coding-gate/1`): per-dimension rates against
the frozen thresholds, the overall rate, the gate verdict, every failure with its task and
dimension, and the per-task breakdown.
"""

import argparse
import json
import os
import sys
from datetime import datetime, timezone

HERE = os.path.dirname(os.path.abspath(__file__))
if HERE not in sys.path:
    sys.path.insert(0, HERE)

import scorer  # noqa: E402
import stub  # noqa: E402


def load_transcripts(path):
    transcripts = {}
    with open(path, encoding="utf-8") as handle:
        for number, line in enumerate(handle, 1):
            line = line.strip()
            if not line:
                continue
            try:
                row = json.loads(line)
            except json.JSONDecodeError as error:
                raise ValueError(f"{path}:{number}: {error}") from error
            if "task" not in row:
                raise ValueError(f"{path}:{number}: no `task`")
            transcripts[row["task"]] = row
    return transcripts


def main(argv=None):
    parser = argparse.ArgumentParser(description="The codex-proficiency gate (D270)")
    parser.add_argument("--model", required=True, help="the model id, or `stub` / `stub-bad`")
    parser.add_argument("--transcripts", help="transcripts.jsonl from a runner (required for a real model)")
    parser.add_argument("--tasks", default=os.path.join(HERE, "tasks.jsonl"))
    parser.add_argument("--out", help="also write the score record to this path")
    parser.add_argument("--json", action="store_true", help="print the score record as JSON")
    parser.add_argument("--quiet", action="store_true", help="print nothing (for the exit code)")
    args = parser.parse_args(argv)

    tasks = scorer.load_tasks(args.tasks)
    if args.transcripts:
        # transcripts win over the stub: `codex models gate stub` passes the runner's transcript
        # file here, so the runner → transcript → scorer chain is what is scored (T193)
        transcripts = load_transcripts(args.transcripts)
    elif args.model in ("stub", "stub-bad"):
        transcripts = stub.transcripts(tasks, "stub-bad" if args.model == "stub-bad" else "stub")
    else:
        print(
            f"E_MODEL_UNAVAILABLE: no transcripts for `{args.model}`: scoring needs a runner "
            f"(M3.5 part 2) — pass --transcripts <file>; `stub` runs the scripted answerer",
            file=sys.stderr,
        )
        return 2

    record = scorer.score_set(tasks, transcripts, args.model)
    record["at"] = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    record["tasks_path"] = os.path.relpath(args.tasks, os.path.dirname(HERE))

    if args.out:
        os.makedirs(os.path.dirname(os.path.abspath(args.out)), exist_ok=True)
        with open(args.out, "w", encoding="utf-8") as handle:
            json.dump(record, handle, indent=2, sort_keys=False)
            handle.write("\n")
    if not args.quiet:
        if args.json:
            print(json.dumps(record, indent=2))
        else:
            print(f"coding gate · model={record['model']} · tasks={record['tasks']} · gate={record['gate']}")
            for dim, item in record["dimensions"].items():
                print(f"  {dim}: {item['passed']}/{item['tasks']} = {item['rate']:.4f} (threshold {item['threshold']}) → {item['verdict']}")
            print(f"  overall: {record['overall']['rate']:.4f} (threshold {record['overall']['threshold']}) → {record['overall']['verdict']}")
            for failure in record["failures"]:
                print(f"  FAIL {failure['task']} · {failure['dimension']}: {failure['finding']}")
    return 0 if record["gate"] == "pass" else 1


if __name__ == "__main__":
    sys.exit(main())
