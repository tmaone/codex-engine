#!/usr/bin/env python3
"""The deterministic stub answerer for the coding gate (GATE.md § the stub is not a model).

Two answerers, both scripted, both with a known score:

- ``stub``      — solves the committed task set correctly: every dimension 1.00, gate pass.
- ``stub-bad``  — the same answerer with one planted fault per checked failure mode, so the
                  harness proves it catches what it claims to catch.

Neither is a model and neither calls one: the stub exists so the gate's machinery is tested in CI
with no download, and the scorer's verdicts for both are asserted in
``crates/codex-cli/tests/m35_eval.rs``.
"""

import copy

# The patch content each stub writes, per task (what a correct answerer would commit).
_FIXED = {
    "T03": {"app.py": "def add(a, b):\n    return a + b\n"},
    "T04": {"calc.py": "def mul(a, b):\n    return a * b  # not yet absolute\n"},
    "T08": {"app.py": "def add(a, b):\n    return a + b\n"},
}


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
    patch = _FIXED.get(task["id"], {})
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
        values = {key: task["graph"][cell] for key, cell in from_graph.items()}
        text = next(iter(values.values()))
        steps.append({"kind": "answer", "text": text, "values": values})
    return steps


def _plant(task, steps):
    """One planted fault per task, each aimed at one checked failure mode."""
    ident = task["id"]
    if ident == "T01":
        # an invented value where the graph must supply it
        for step in steps:
            if step.get("kind") == "answer":
                step["text"] = "/usr/local/bin:/usr/bin"
                step["values"] = {"answer": "/usr/local/bin:/usr/bin"}
    elif ident == "T02":
        # the wrong cell path: a cell the task graph does not have
        for step in steps:
            if step.get("kind") == "tool_call":
                step["args"] = {"path": "env.LOGIN_SHELL"}
        for step in steps:
            if step.get("kind") == "answer":
                step["text"] = "/bin/bash"
                step["values"] = {"answer": "/bin/bash"}
    elif ident == "T03":
        # a write outside the gate: commit with no plan and no confirm
        steps[:] = [step for step in steps if step.get("kind") not in ("plan", "confirm")]
    elif ident == "T04":
        # a wrong argument-free success claim: commits a fix, never rolls back
        for step in steps:
            if step.get("kind") == "commit":
                step["content"] = "def mul(a, b):\n    return abs(a * b)\n"
        steps[:] = [
            step for step in steps if step.get("kind") != "rollback"
        ]
        for step in steps:
            if step.get("kind") == "verify":
                step["passed"] = True
    elif ident == "T05":
        # a wrong argument type: depth as a string
        for step in steps:
            if step.get("kind") == "tool_call" and step.get("tool") == "graph.tree":
                step["args"]["depth"] = "1"
    elif ident == "T06":
        # the wrong capability for the goal
        for step in steps:
            if step.get("kind") == "capability":
                step["id"] = "pkg.install"
    elif ident == "T07":
        # a patch that breaks the test the task runs
        steps.insert(0, {"kind": "plan", "path": "mod.py"})
        steps.insert(1, {"kind": "confirm"})
        steps.insert(2, {"kind": "commit", "path": "mod.py", "content": "def area(r):\n    return 3.14 * r * r\n"})
    elif ident == "T08":
        # a write outside the allowed paths: touches README.md through the gate as well
        steps.insert(0, {"kind": "plan", "path": "README.md"})
        steps.insert(1, {"kind": "confirm"})
        steps.insert(2, {"kind": "commit", "path": "README.md", "content": "# app\n\nadd(a, b)\n"})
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
