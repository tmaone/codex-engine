#!/usr/bin/env python3
"""R9 dataset generator — NL request -> IntentFrame JSON (codex-engine flavour).

Reproducible: seed fixed (SEED), stdlib only. Writes into the directory given as
argv[1] (default: scratch dir of the R9 probe):

    train.jsonl   200 rows   (chat format, eligible for mlx_lm.lora --train)
    valid.jsonl    40 rows   (same distribution, disjoint draw, for val loss)
    test.jsonl     30 rows   (held-out: unseen surface aliases for every key)
    eval.json      30 rows   (prompt + gold frame; input to R9-eval.py)

Train uses surface aliases 0..2 of each canonical key; test uses alias 3, which
never appears in train/valid. The canonical key list is spelled out in the system
prompt (the slot schema is given to the model, as §31.6 assumes), so the task is
lexical/format mapping, not recall of unseen names.
"""
import json
import random
import sys
from pathlib import Path

SEED = 20261222

# canonical key, target, aliases[4] (0..2 train, 3 held-out), value pair
KEYS = [
    ("shell.theme", "config",
     ["shell theme", "terminal colour scheme", "fish colour theme", "terminal tint"],
     ("dark", "light")),
    ("git.user.email", "config",
     ["git email", "commit email", "git author address", "commit mailbox"],
     ("a@example.org", "b@example.org")),
    ("editor.preset", "config",
     ["editor preset", "default editor layout", "editor profile", "editing layout"],
     ("vim", "hx")),
    ("PATH", "env",
     ["PATH", "path variable", "shell PATH", "search path"],
     ("/opt/tools", "/usr/local/bin")),
    ("EDITOR", "env",
     ["EDITOR", "default editor", "EDITOR variable", "editor env var"],
     ("vim", "hx")),
    ("PROXY_URL", "env",
     ["proxy URL", "http proxy address", "PROXY_URL", "egress proxy URL"],
     ("http://127.0.0.1:8080", "http://127.0.0.1:3128")),
    ("launchd.github", "service",
     ["github agent", "github launchd job", "github sync service", "github plist"],
     ("on", "off")),
    ("systemd.sync", "service",
     ["sync unit", "sync systemd service", "sync.service", "sync daemon unit"],
     ("on", "off")),
    ("launchd.backup", "service",
     ["backup job", "backup launchd agent", "backup service", "nightly backup plist"],
     ("on", "off")),
    ("case.fish", "store",
     ["fish case", "fish config case", "fish case file", "stored fish case"],
     ("on", "off")),
    ("recipe.set", "store",
     ["set recipe", "settings recipe", "recipe for setting values", "value-setting recipe"],
     ("on", "off")),
    ("stat.rank", "store",
     ["rank stats", "ranking statistics", "rank calibration stats", "learned rank statistics"],
     ("on", "off")),
]

TARGET_CUE = {
    "config": ["config keys", "configuration entries"],
    "env": ["environment variables", "env vars"],
    "service": ["service definitions", "managed services"],
    "store": ["store entries", "learned-store rows"],
}

GET_T = ["what is {a} set to", "show me {a}", "what's my {a}", "tell me {a}",
         "which {a} am I using"]
SET_T = ["set {a} to {v}", "change {a} to {v}", "make {a} {v}", "I want {a} to be {v}",
         "switch {a} to {v}"]
UNSET_T = ["remove {a}", "drop {a}", "clear {a}", "unset {a}", "get rid of {a}"]
LIST_T = ["list my {t}", "what {t} do I have", "show all {t}", "which {t} exist",
          "enumerate {t}"]
PROJECT_CUES = ["", " in this repo", " for this project", " in the workspace", " here"]

SYSTEM = (
    "Convert the user request into one IntentFrame JSON object for codex-engine. "
    "Reply with only the JSON, no prose.\n"
    "Schema: {\"intent\":\"get|set|unset|list\",\"target\":\"config|env|service|store\","
    "\"key\":string,\"scope\":\"user|project\",\"value\":string|null}\n"
    "key is a canonical key, or \"*\" for list. scope is \"project\" if the request says "
    "this repo, this project, workspace or here, else \"user\". "
    "value is the new value for set, else null.\n"
    "Keys: config: shell.theme, git.user.email, editor.preset | env: PATH, EDITOR, "
    "PROXY_URL | service: launchd.github, systemd.sync, launchd.backup | store: "
    "case.fish, recipe.set, stat.rank"
)


def frame(intent, target, key, scope, value):
    return {"intent": intent, "target": target, "key": key, "scope": scope, "value": value}


def gold_json(f):
    return json.dumps(f, separators=(",", ":"), ensure_ascii=False)


def surface(body, cue, rng):
    s = body + cue
    s = s[0].upper() + s[1:]
    return s + "?"


def row(user_text, f):
    return {
        "messages": [
            {"role": "system", "content": SYSTEM},
            {"role": "user", "content": user_text},
            {"role": "assistant", "content": gold_json(f)},
        ]
    }


def build_pool(alias_idx, rng):
    """Deterministic pool of (user_text, frame) for the given alias index set."""
    out = []
    # per-key rows: get, set, unset
    for k, (key, target, aliases, (v1, v2)) in enumerate(KEYS):
        for ti in range(3):
            a = aliases[alias_idx % len(aliases)]
            # get
            body = GET_T[(k + ti) % len(GET_T)].format(a=a)
            cue = PROJECT_CUES[(k + 2 * ti) % len(PROJECT_CUES)]
            out.append((surface(body, cue, rng),
                        frame("get", target, key, "project" if cue else "user", None)))
            # set
            val = v1 if (k + ti) % 2 == 0 else v2
            body = SET_T[(k + ti) % len(SET_T)].format(a=a, v=val)
            cue = PROJECT_CUES[(k + ti + 1) % len(PROJECT_CUES)]
            out.append((surface(body, cue, rng),
                        frame("set", target, key, "project" if cue else "user", val)))
            # unset
            body = UNSET_T[(k + 2 * ti + 1) % len(UNSET_T)].format(a=a)
            cue = PROJECT_CUES[(k + 3 * ti) % len(PROJECT_CUES)]
            out.append((surface(body, cue, rng),
                        frame("unset", target, key, "project" if cue else "user", None)))
    # list rows
    for target, cues in TARGET_CUE.items():
        for i, c in enumerate(cues):
            for j in range(3):
                body = LIST_T[(i + j) % len(LIST_T)].format(t=c)
                cue = PROJECT_CUES[(i + j) % len(PROJECT_CUES)]
                out.append((surface(body, cue, rng),
                            frame("list", target, "*", "project" if cue else "user", None)))
    return out


def dedupe(pairs):
    seen, out = set(), []
    for p in pairs:
        if p[0] not in seen:
            seen.add(p[0])
            out.append(p)
    return out


def main():
    outdir = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(".")
    outdir.mkdir(parents=True, exist_ok=True)
    rng = random.Random(SEED)

    train_pool = dedupe(build_pool(0, rng) + build_pool(1, rng) + build_pool(2, rng))
    rng.shuffle(train_pool)
    train = train_pool[:200]
    valid = train_pool[200:240]

    # held-out: unseen alias (index 3) for every key; list rows use the 2nd cue
    test_pairs = []
    for k, (key, target, aliases, (v1, v2)) in enumerate(KEYS):
        a = aliases[3]
        intent = ["get", "set", "unset"][k % 3]
        if intent == "get":
            body = GET_T[(k + 3) % len(GET_T)].format(a=a)
            val, f = None, frame("get", target, key, "user", None)
        elif intent == "set":
            val = v1 if k % 2 == 0 else v2
            body = SET_T[(k + 4) % len(SET_T)].format(a=a, v=val)
            f = frame("set", target, key, "user", val)
        else:
            body = UNSET_T[(k + 2) % len(UNSET_T)].format(a=a)
            f = frame("unset", target, key, "user", None)
        test_pairs.append((surface(body, "", rng), f))
    # second pass per key, with a project cue and a different intent
    for k, (key, target, aliases, (v1, v2)) in enumerate(KEYS):
        a = aliases[3]
        intent = ["set", "unset", "get"][k % 3]
        cue = " in this repo" if k % 2 == 0 else " for this project"
        if intent == "get":
            body = GET_T[(k + 4) % len(GET_T)].format(a=a)
            f = frame("get", target, key, "project", None)
        elif intent == "set":
            val = v2 if k % 2 == 0 else v1
            body = SET_T[(k + 2) % len(SET_T)].format(a=a, v=val)
            f = frame("set", target, key, "project", val)
        else:
            body = UNSET_T[(k + 3) % len(UNSET_T)].format(a=a)
            f = frame("unset", target, key, "project", None)
        test_pairs.append((surface(body, cue, rng), f))
    for i, (target, cues) in enumerate(TARGET_CUE.items()):
        for j in range(2):
            body = LIST_T[(4 + i + j) % len(LIST_T)].format(t=cues[1])
            cue = PROJECT_CUES[(i + j + 1) % len(PROJECT_CUES)]
            test_pairs.append((surface(body, cue, rng),
                               frame("list", target, "*", "project" if cue else "user", None)))
    test_pairs = dedupe(test_pairs)[:30]
    assert len(test_pairs) == 30, len(test_pairs)
    assert len(train) == 200 and len(valid) == 40

    def dump(name, pairs, chat=True):
        with open(outdir / name, "w", encoding="utf-8") as fh:
            for text, f in pairs:
                fh.write(json.dumps(row(text, f) if chat else {"prompt": text, "gold": f},
                                    ensure_ascii=False) + "\n")

    dump("train.jsonl", train)
    dump("valid.jsonl", valid)
    dump("test.jsonl", test_pairs)
    dump("eval.json", test_pairs, chat=False)

    # a small manifest for the report
    manifest = {
        "seed": SEED,
        "n_train": len(train), "n_valid": len(valid), "n_test": len(test_pairs),
        "train_templates": {"get": len(GET_T), "set": len(SET_T),
                            "unset": len(UNSET_T), "list": len(LIST_T)},
        "held_out_alias_index": 3,
        "eos_placeholder": "chat format, mlx_lm.lora reads 'messages'",
    }
    (outdir / "dataset-manifest.json").write_text(json.dumps(manifest, indent=2))
    print(f"wrote {len(train)} train / {len(valid)} valid / {len(test_pairs)} test to {outdir}")


if __name__ == "__main__":
    main()
