#!/usr/bin/env python3
"""R-PROG-7 measured pilot: local LLM extracts a ProgramSpec from real docs.

build  : render the corpus (man pages via `mandoc -T utf8 | col -b`, help via
         `--help`/`-h`) into PROG-r7-pilot-corpus.json + PROG-r7-pilot-docs/*.txt
run    : one llama-completion call per doc, grammar-constrained by JSON schema,
         output appended to PROG-r7-pilot-<tag>.jsonl
score  : schema validity, field population, option-name faithfulness (every
         extracted option must occur in the source window), long-option recall
"""
import json
import os
import re
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
DOCS = os.path.join(HERE, "PROG-r7-pilot-docs")
CORPUS = os.path.join(HERE, "PROG-r7-pilot-corpus.json")
SCHEMA = os.path.join(HERE, "PROG-r7-pilot-schema.json")
SYS = os.path.join(HERE, "PROG-r7-pilot-system.txt")
MODELS = "/Users/mds/.hermes/cache/scratch/codex-research-R1/models"
MAX_CHARS = 6000

# (name, kind, arg)  kind: man | help
PROGRAMS = [
    ("ls", "man", None), ("grep", "man", None), ("tar", "man", None), ("rsync", "man", None),
    ("jq", "man", None), ("chmod", "man", None), ("ps", "man", None), ("sed", "man", None),
    ("find", "man", None), ("date", "man", None), ("ssh", "man", None), ("curl", "man", None),
    ("git-commit", "help", "git commit -h"), ("brew", "help", "brew --help"),
    ("grep-help", "help", "grep --help"), ("tar-help", "help", "tar --help"),
]

SCHEMA_OBJ = {
    "type": "object", "additionalProperties": False,
    "required": ["name", "summary", "usage", "args", "options", "env", "files", "subcommands"],
    "properties": {
        "name": {"type": "string"},
        "summary": {"type": "string"},
        "usage": {"type": "string"},
        "args": {"type": "array", "maxItems": 6, "items": {
            "type": "object", "additionalProperties": False, "required": ["name", "arity", "kind"],
            "properties": {"name": {"type": "string"}, "arity": {"enum": ["0", "1", "n"]},
                           "kind": {"enum": ["path", "file", "dir", "url", "device", "pattern", "enum",
                                             "number", "duration", "config", "other"]}}}},
        "options": {"type": "array", "maxItems": 60, "items": {
            "type": "object", "additionalProperties": False, "required": ["name", "arg", "kind"],
            "properties": {"name": {"type": "string"}, "arg": {"type": "boolean"},
                           "kind": {"enum": ["path", "file", "dir", "url", "device", "pattern", "enum",
                                             "number", "duration", "config", "other", "flag"]}}}},
        "env": {"type": "array", "maxItems": 20, "items": {"type": "string"}},
        "files": {"type": "array", "maxItems": 20, "items": {"type": "string"}},
        "subcommands": {"type": "array", "maxItems": 30, "items": {"type": "string"}},
    },
}

SYSTEM_TEXT = """You extract a program specification from documentation for a command line program.
Rules:
- Output one JSON object and nothing else.
- List only options whose names literally appear in the documentation text. Copy the name with its leading dashes, e.g. "--verbose" or "-l".
- Never invent an option, variable or file. If the text does not mention one, give an empty list.
- "arg" is true when the option takes a value, false when it is a flag.
- "usage" is the syntax line, copied as written.
- Keep summary to one sentence.
"""


def render(name, kind, arg):
    if kind == "man":
        p = subprocess.run(["mandoc", "-T", "utf8", f"/usr/share/man/man1/{name}.1"], capture_output=True, text=True)
        txt = p.stdout
        txt = subprocess.run(["col", "-b"], input=txt, capture_output=True, text=True).stdout
        if len(txt) < 200:
            txt = subprocess.run(["man", name], capture_output=True, text=True, env={**os.environ, "MANPAGER": "cat", "LC_ALL": "C"}).stdout
        src = f"mandoc -T utf8 /usr/share/man/man1/{name}.1 | col -b"
    else:
        cmd = arg.split() if arg else [name, "--help"]
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=10,
                           env={**os.environ, "LC_ALL": "C", "PAGER": "cat"}, stdin=subprocess.DEVNULL)
        txt = p.stdout or p.stderr
        src = " ".join([name.replace("-help", "")] + cmd)
    txt = txt.replace("\\b", "").replace("\t", " ")
    lines = [ln.rstrip() for ln in txt.splitlines()]
    out, total = [], 0
    for ln in lines:
        if total + len(ln) + 1 > MAX_CHARS:
            break
        out.append(ln)
        total += len(ln) + 1
    return "\n".join(out), src, len(txt)


def build():
    os.makedirs(DOCS, exist_ok=True)
    json.dump(SCHEMA_OBJ, open(SCHEMA, "w"), indent=1)
    open(SYS, "w").write(SYSTEM_TEXT)
    corpus = []
    for name, kind, arg in PROGRAMS:
        txt, src, full = render(name, kind, arg)
        fp = os.path.join(DOCS, name + ".txt")
        open(fp, "w").write(txt)
        corpus.append({"name": name, "kind": kind, "source_cmd": src, "chars_full": full,
                       "chars_window": len(txt), "doc": fp})
        print(name, kind, "full", full, "window", len(txt), flush=True)
    json.dump(corpus, open(CORPUS, "w"), indent=1)


def run(tag, model_file, names, n_predict=None, ctx=8192):
    n_predict = n_predict or int(os.environ.get("N_PREDICT", "900"))
    corpus = {c["name"]: c for c in json.load(open(CORPUS))}
    out_path = os.path.join(HERE, f"PROG-r7-pilot-{tag}.jsonl")
    out = open(out_path, "a")
    for name in names:
        c = corpus[name]
        prompt = ("<|im_start|>system\n" + SYSTEM_TEXT + "<|im_end|>\n<|im_start|>user\n"
                  "DOCUMENTATION:\n" + open(c["doc"]).read() +
                  "\n\nExtract the ProgramSpec JSON for this program.<|im_end|>\n"
                  "<|im_start|>assistant\n<think>\n\n</think>\n\n")
        pf = os.path.join(DOCS, name + ".prompt.txt")
        open(pf, "w").write(prompt)
        schema_path = SCHEMA
        suffix = os.environ.get("SCHEMA_SUFFIX")
        if suffix:
            s2 = json.loads(json.dumps(SCHEMA_OBJ))
            s2["properties"]["options"]["items"]["properties"]["name"]["pattern"] = "^-{1,2}[A-Za-z0-9]"
            schema_path = os.path.join(HERE, f"PROG-r7-pilot-schema-{suffix}.json")
            json.dump(s2, open(schema_path, "w"))
        cmd = ["/opt/homebrew/bin/llama-completion", "-m", os.path.join(MODELS, model_file),
               "-f", pf, "-jf", schema_path, "-no-cnv",
               "-c", str(ctx), "-n", str(n_predict), "-t", "4", "-ngl", "999",
               "--temp", "0", "--seed", "42", "--reasoning", "off", "--no-warmup",
               "--no-display-prompt", "--simple-io", "-fa", "auto", "--perf"]
        t0 = time.time()
        try:
            p = subprocess.run(cmd, capture_output=True, text=True, timeout=600, stdin=subprocess.DEVNULL)
            raw, rc, err = p.stdout, p.returncode, p.stderr[-400:]
        except subprocess.TimeoutExpired:
            raw, rc, err = "", 124, "timeout"
        wall = time.time() - t0
        # llama-completion prints timings to stderr; keep the raw text for audit
        open(os.path.join(DOCS, name + f".{tag}.out"), "w").write(raw)
        open(os.path.join(DOCS, name + f".{tag}.err"), "w").write(err)
        rec = {"name": name, "tag": tag, "model": model_file, "wall_s": round(wall, 2), "rc": rc,
               "raw_chars": len(raw), "err_tail": err}
        out.write(json.dumps(rec) + "\n")
        out.flush()
        print(name, tag, round(wall, 1), rc, len(raw), flush=True)


def extract_json(text):
    s = text.strip()
    i, j = s.find("{"), s.rfind("}")
    if i < 0 or j < 0:
        return None, "no braces"
    try:
        return json.loads(s[i:j + 1]), None
    except Exception as e:  # noqa: BLE001
        return None, str(e)


LONG = re.compile(r"(?<![\w-])--[A-Za-z][A-Za-z0-9][A-Za-z0-9-]*")
SHORT = re.compile(r"(?<![\w-])-[A-Za-z0-9?]\b")


def score(tag):
    corpus = {c["name"]: c for c in json.load(open(CORPUS))}
    rows = []
    for rec in [json.loads(l) for l in open(os.path.join(HERE, f"PROG-r7-pilot-{tag}.jsonl"))]:
        name = rec["name"]
        c = corpus[name]
        doc = open(c["doc"]).read()
        raw = open(os.path.join(DOCS, name + f".{tag}.out")).read()
        obj, err = extract_json(raw)
        row = {"name": name, "kind": c["kind"], "chars": c["chars_window"], "wall_s": rec["wall_s"],
               "parse_error": err}
        if obj is None:
            row["schema_valid"] = False
            rows.append(row)
            continue
        # schema check: keys, types, enums
        ok = set(obj.keys()) == set(SCHEMA_OBJ["required"])
        for k in ("args", "options", "env", "files", "subcommands"):
            if not isinstance(obj.get(k), list):
                ok = False
        for o in obj.get("options", []):
            if not isinstance(o, dict) or set(o.keys()) != {"name", "arg", "kind"}:
                ok = False
            elif o.get("kind") not in SCHEMA_OBJ["properties"]["options"]["items"]["properties"]["kind"]["enum"]:
                ok = False
        for a in obj.get("args", []):
            if not isinstance(a, dict) or a.get("arity") not in ("0", "1", "n"):
                ok = False
        row["schema_valid"] = ok
        opts = [o["name"] for o in obj.get("options", []) if isinstance(o, dict) and o.get("name")]
        norm = lambda s: s.strip().strip("`'\",;:")  # noqa: E731
        opts = [norm(o) for o in opts]
        def present(o):
            if re.search(r"(?<![\w-])" + re.escape(o) + r"(?![\w-])", doc):
                return "exact"
            if not o.startswith("-") and re.search(r"(?<![\w-])--?" + re.escape(o) + r"(?![\w-])", doc):
                return "unprefixed"
            if o.startswith("-") and re.search(r"(?<![\w-])" + re.escape(o.lstrip("-")) + r"(?![\w-])", doc):
                return "bare"
            return "absent"
        kinds = {o: present(o) for o in opts}
        invented = [o for o in opts if kinds[o] == "absent"]
        unprefixed = [o for o in opts if kinds[o] in ("unprefixed", "bare")]
        longs_src = sorted(set(LONG.findall(doc)))
        longs_out = set(o for o in opts if o.startswith("--"))
        row.update({
            "n_options": len(opts), "n_invented": len(invented), "invented_sample": invented[:8],
            "n_unprefixed": len(unprefixed), "unprefixed_sample": unprefixed[:6],
            "n_args": len(obj.get("args", [])), "n_env": len(obj.get("env", [])),
            "n_files": len(obj.get("files", [])), "n_subcommands": len(obj.get("subcommands", [])),
            "longs_src": len(longs_src), "longs_recalled": len([x for x in longs_src if x in longs_out]),
            "long_recall": round(len([x for x in longs_src if x in longs_out]) / max(1, len(longs_src)), 3),
            "summary_chars": len(obj.get("summary", "")), "usage_chars": len(obj.get("usage", "")),
        })
        rows.append(row)
        print(json.dumps(row), flush=True)
    json.dump(rows, open(os.path.join(HERE, f"PROG-r7-pilot-{tag}-score.json"), "w"), indent=1)
    valid = [r for r in rows if r.get("schema_valid")]
    tot_opts = sum(r.get("n_options", 0) for r in valid)
    tot_inv = sum(r.get("n_invented", 0) for r in valid)
    tot_unp = sum(r.get("n_unprefixed", 0) for r in valid)
    print("\nSUMMARY", tag, "n", len(rows), "schema_valid", len(valid),
          "options", tot_opts, "invented", tot_inv, "unprefixed", tot_unp,
          "mean_long_recall", round(sum(r["long_recall"] for r in valid) / max(1, len(valid)), 3),
          "mean_wall", round(sum(r["wall_s"] for r in rows) / len(rows), 1))


if __name__ == "__main__":
    if sys.argv[1] == "build":
        build()
    elif sys.argv[1] == "run":
        tag, model = sys.argv[2], sys.argv[3]
        names = sys.argv[4:] or [p[0] for p in PROGRAMS]
        run(tag, model, names)
    elif sys.argv[1] == "score":
        score(sys.argv[2])
