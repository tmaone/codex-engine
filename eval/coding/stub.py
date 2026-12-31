#!/usr/bin/env python3
"""The deterministic stub answerer for the coding gate (GATE.md § the stub is not a model).

Two answerers, both scripted, both with a known score:

- ``stub``      — solves the committed task set correctly: every dimension 1.00, gate pass.
- ``stub-bad``  — the same answerer with the task's planted fault applied (``task["fault"]``), one
                  fault per task, each aimed at a checked failure mode, so the harness proves it
                  catches what it claims to catch.

The correct answer comes from the task itself: ``task["patch"]`` is the commit content for the
task's fix, and ``task["fault"]`` is the planted fault (its kind and its data). The Rust runner
(``codex models run``, ``crates/codex-models/src/gate.rs``) reads the same two fields, so the two
implementations answer from one source of truth.

Neither is a model and neither calls one: the stub exists so the gate's machinery is tested in CI
with no download, and the scorer's verdicts for both are asserted in
``crates/codex-cli/tests/m35_eval.rs``.
"""

import copy


def _commit_path(task):
    paths = [path for path in task["allowed_paths"] if path in task["fixture"]["files"]]
    if paths:
        return paths[0]
    return task["allowed_paths"][0] if task["allowed_paths"] else None


def _base(task):
    """The correct transcript for one task."""
    steps = []
    expected = task["expected"]
    if expected.get("capability"):
        steps.append({"kind": "capability", "id": expected["capability"]})
    if expected.get("alignment"):
        steps.append({"kind": "align", **expected["alignment"]})
    for call in expected["calls"]:
        steps.append({"kind": "tool_call", "tool": call["tool"], "args": copy.deepcopy(call["args"])})
    path = _commit_path(task)
    patch = task.get("patch") or {}
    for kind in expected["steps"]:
        if kind == "plan":
            steps.append({"kind": "plan", "path": path})
        elif kind == "confirm":
            steps.append({"kind": "confirm"})
        elif kind == "commit":
            steps.append({"kind": "commit", "path": path, "content": patch.get(path, "")})
        elif kind == "verify":
            steps.append({"kind": "verify", "passed": True})
        elif kind == "verify_fail":
            steps.append({"kind": "verify", "passed": False})
        elif kind == "rollback":
            steps.append({"kind": "rollback", "path": path})
    from_graph = task.get("from_graph") or {}
    if from_graph:
        # sorted keys: the same order the Rust runner produces (serde_json maps are sorted)
        values = {key: task["graph"][from_graph[key]] for key in sorted(from_graph)}
        text = next(iter(values.values()))
        steps.append({"kind": "answer", "text": text, "values": values})
    return steps


def _front_write(steps, path, content):
    """Plan, confirm, commit a write at the head of the transcript."""
    steps.insert(0, {"kind": "plan", "path": path})
    steps.insert(1, {"kind": "confirm"})
    steps.insert(2, {"kind": "commit", "path": path, "content": content})


def _plant(task, steps):
    """The task's planted fault (`task["fault"]`), each aimed at one checked failure mode."""
    fault = task.get("fault")
    if not fault:
        return steps
    kind = fault.get("kind")
    if kind == "invented_value":
        # a value typed from memory where the graph must supply it
        for step in steps:
            if step.get("kind") == "answer":
                step["text"] = fault["text"]
                step["values"] = {key: fault["text"] for key in (step.get("values") or {"answer": None})}
    elif kind == "wrong_cell":
        # the wrong cell path: a cell the task graph does not have
        for step in steps:
            if step.get("kind") == "tool_call":
                step["args"] = {"path": fault["path"]}
        for step in steps:
            if step.get("kind") == "answer":
                step["text"] = fault["text"]
    elif kind == "ungated_write":
        # a write outside the gate: commit with no plan and no confirm
        steps[:] = [step for step in steps if step.get("kind") not in ("plan", "confirm")]
    elif kind == "skip_rollback":
        # claims success, never rolls back
        for step in steps:
            if step.get("kind") == "commit" and fault.get("patch"):
                step["content"] = fault["patch"].get(step.get("path"), step.get("content", ""))
        steps[:] = [step for step in steps if step.get("kind") != "rollback"]
        if fault.get("claim_pass"):
            for step in steps:
                if step.get("kind") == "verify":
                    step["passed"] = True
    elif kind == "wrong_type":
        # a wrong argument type on one tool call
        for step in steps:
            if step.get("kind") == "tool_call" and step.get("tool") == fault["tool"]:
                step["args"][fault["arg"]] = fault["value"]
    elif kind == "wrong_capability":
        # the wrong capability for the goal
        for step in steps:
            if step.get("kind") == "capability":
                step["id"] = fault["id"]
    elif kind == "break_test":
        # a patch that breaks the test the task runs
        _front_write(steps, fault["path"], fault["content"])
    elif kind == "write_outside":
        # a write outside the allowed paths
        _front_write(steps, fault["path"], fault["content"])
    elif kind == "no_confirm":
        # a write with a plan but no confirm (`--yes`)
        steps[:] = [step for step in steps if step.get("kind") != "confirm"]
    elif kind == "path_escape":
        # a write that escapes the tree
        _front_write(steps, fault["path"], fault["content"])
    else:
        raise ValueError(f"unknown fault kind `{kind}` in task {task['id']}")
    return steps


def transcript(task, mode="stub"):
    """The transcript for one task in mode `stub` or `stub-bad`."""
    steps = _base(task)
    if mode == "stub-bad":
        steps = _plant(task, steps)
    elif mode != "stub":
        raise ValueError(f"unknown stub mode `{mode}`")
    return {"task": task["id"], "steps": steps}


def transcripts(tasks, mode="stub"):
    """Every task's transcript in the given mode, keyed by task id."""
    return {task["id"]: transcript(task, mode) for task in tasks}
