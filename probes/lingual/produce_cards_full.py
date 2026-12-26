#!/usr/bin/env python3
"""probes/lingual/produce_cards_full.py — 2-R70 resumable full produce driver for `card.description`.

Selects the eligible cards (available_words >= 400, 3,539 in the 12,877-card store, 2-R68), produces
each card's synth description with the ultra tier (Qwen4-35B-A3B GSQ-RCO IQ2_S + ngram, the 2-R42
recipe, P-desc-card-v1 prompt over the 12k document window, greedy JSON-schema call), applies the
protocol 26 §3.1 sentence-boundary cut when the reply is above the 1,000-word cap, gates with
`lingual/gate.py` (ling-gate-v1.1, the 2-R67/2-R69 release rule version) and, where the synth text
is still rejected, falls back to the card's extractive description with the rejected synth's
gate.failures recorded (protocol 26 §5).  Each record is one line appended to the release JSONL
(`data/lingual/releases/<release_id>/records/card_description.jsonl`, protocol 26 §2 shape) and the
state file (`data/lingual/cards-full/state.json`) is checkpointed every N records.

The driver manages llama-server itself: starts it once (log -> data/lingual/cards-full/
llama-server.log), waits for /health, restarts it on a failed call, stops it at the end.

Subcommands
  select    build data/lingual/cards-full/selection.json (rule + ordered list of eligible cards)
  produce   produce records (resumable; --limit N; --dry-run)
  manifest  rebuild the release dir's manifest / gate-report / release.json / index.sqlite from the
            appended records (store.build_release) and sync state.json
  status    print state + progress tail

Launch (detached):
  nohup python3 probes/lingual/produce_cards_full.py produce >> data/lingual/cards-full/driver.log 2>&1 &
"""
from __future__ import annotations

import argparse
import collections
import glob
import json
import os
import signal
import subprocess
import sys
import time
import urllib.request

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HERE = os.path.dirname(os.path.abspath(__file__))
for _p in (os.path.join(REPO, "lingual"), os.path.join(REPO, "eval"), HERE):
    if _p not in sys.path:
        sys.path.insert(0, _p)
import gate as G  # noqa: E402
import store as ST  # noqa: E402
import anchors as AN  # noqa: E402
import context as CTX  # noqa: E402
import produce_pilot as PP  # noqa: E402

ROOT = os.path.join(REPO, "data", "lingual", "cards-full")
SELECTION = os.path.join(ROOT, "selection.json")
STATE = os.path.join(ROOT, "state.json")
PROGRESS = os.path.join(ROOT, "progress.jsonl")
ATTEMPTS = os.path.join(ROOT, "synth_attempts.jsonl")
ERRORS = os.path.join(ROOT, "errors.jsonl")
DRIVER_LOG = os.path.join(ROOT, "driver.log")
SERVER_LOG = os.path.join(ROOT, "llama-server.log")
SERVER_PID = os.path.join(ROOT, "llama-server.pid")

KIND = "card.description"
PROMPT_FILE = "card.description.md"
PROMPT_FILE_PLAN = "card.description.v3.md"      # ctxplan-v1 feed (protocol 26 §4b/§4d)
N_PREDICT = 2400
MIN_WORDS = 400
MAX_WORDS = 1000
AW_MIN = 400
DEFAULT_RELEASE = "2026-12-26.3"
MODEL = "qwen4-35b-a3b-iq2_s"
GGUF = os.path.join(REPO, "data", "models", "qwen4-35b", "Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf")
PLE = os.path.join(REPO, "data", "models", "qwen4-35b", "ngram", "Qwen4-35B-A3B-ngram-Q8_0.gguf")
LLAMA_BIN = os.environ.get("LLAMA_SERVER_BIN") or "llama-server"
RECIPE = ("llama-server -m data/models/qwen4-35b/Qwen4-35B-A3B-GSQ-RCO-IQ2_S-00001-of-00002.gguf "
          "--ple data/models/qwen4-35b/ngram/Qwen4-35B-A3B-ngram-Q8_0.gguf --host 127.0.0.1 --port {port} "
          "-ngl 99 -np 1 -c {ctx} -ctk q4_0 -ctv q4_0 --cache-ram 0 --jinja --reasoning-effort low "
          "--no-warmup -t {threads} -b 512 -ub 256 -ncmoe {ncmoe}")
PRODUCER_RECIPE = ("2-R42 §2.2 ultra recipe (Qwen4-35B-A3B GSQ-RCO IQ2_S + ngram Q8_0, -c {ctx}, "
                   "-b 512 -ub 256 -ncmoe {ncmoe}, wired limit 13824; no -fa, no draft-mtp); "
                   "P-desc-card-v1, 12k window, greedy")


def _now() -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())


def log(msg: str) -> None:
    line = f"{time.strftime('%Y-%m-%d %H:%M:%S')} {msg}"
    print(line, flush=True)


def atomic_write_json(path: str, obj) -> None:
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tmp = path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(obj, f, ensure_ascii=False, indent=1)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, path)


def append_line(path: str, obj) -> None:
    """Append one JSON line atomically: a single O_APPEND write + fsync."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    data = (json.dumps(obj, ensure_ascii=False) + "\n").encode("utf-8")
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o644)
    try:
        os.write(fd, data)
        os.fsync(fd)
    finally:
        os.close(fd)


def target_for(aw: int, cap: int | None = 800) -> int:
    t = min(max(int(round(aw / 100.0)) * 100, MIN_WORDS), MAX_WORDS)
    if cap:
        t = min(t, cap)
    return t


# --------------------------------------------------------------------------- selection
def cmd_select(args) -> dict:
    """Eligible cards: description.value.available_words >= 400 (the 2-R68 rule, 3,539 cards).
    Ordered round-robin over families (program-sorted inside a family) so a stopped run is balanced."""
    t0 = time.time()
    paths = sorted(glob.glob(os.path.join(AN.CARD_ROOT, "*", "*", "card.json")))
    pools = collections.defaultdict(list)
    n_cards = 0
    short_ids = []
    for p in paths:
        snap = p.split(os.sep)[-3]
        if snap.startswith("_"):
            continue
        try:
            c = json.load(open(p))
        except Exception:
            continue
        n_cards += 1
        dv = (c.get("description") or {}).get("value") or {}
        aw = dv.get("available_words") or 0
        if aw < AW_MIN:
            continue
        fam = snap.split("-")[0]
        prog = ((c.get("program") or {}).get("value") or {}).get("name") or os.path.basename(os.path.dirname(p))
        w = AN.doc_window_text(c, snap, prog)
        q = w.get("quote") or ""
        ww = len(q.split())
        wid = f"card:{snap}:{prog}"
        ws = not (len(q) >= 2000 and ww >= MIN_WORDS)
        if ws:
            short_ids.append(wid)
        pools[fam].append({
            "item_id": wid, "kind": KIND, "snapshot": snap, "family": fam, "host": snap, "program": prog,
            "available_words": aw, "n_options": len((c.get("options") or {}).get("value") or []),
            "min": MIN_WORDS, "max": MAX_WORDS, "target_band": target_for(aw, None),
            "window_words": ww, "window_chars": len(q), "window_short": ws,
            "window_file": w.get("file"), "window_how": w.get("how"),
            "card_path": os.path.relpath(p, REPO),
        })
    for f in pools:
        pools[f].sort(key=lambda x: x["program"])
    items = []
    fams = sorted(pools)
    for i in range(max((len(v) for v in pools.values()), default=0)):
        for f in fams:
            if i < len(pools[f]):
                items.append(pools[f][i])
    meta = {
        "schema": "lingual-card-produce-selection-v1", "round": "2-R70", "created": _now(),
        "rule": {
            "eligible": f"description.value.available_words >= {AW_MIN} (the 2-R68 / protocol 26 §3 floor rule); "
                        f"no other filter — a card whose 12k document window is short of {MIN_WORDS} words is "
                        f"kept and flagged window_short (its synth is expected to fall back to extractive)",
            "universe": f"{n_cards} cards under data/cards/*/*/card.json (9 snapshot stores, 2026-12-26)",
            "order": "round-robin over families, program-sorted within a family (deterministic, no seed)",
            "window": "AN.doc_window_text(card, snapshot, program) first 12,000 chars; window_short when "
                      "chars < 2000 or words < 400",
        },
        "counts": {"cards_scanned": n_cards, "eligible": len(items), "window_short": len(short_ids),
                   "window_ok": len(items) - len(short_ids)},
        "by_family": dict(collections.Counter(x["family"] for x in items)),
        "window_short_ids": short_ids,
        "items": items,
    }
    os.makedirs(ROOT, exist_ok=True)
    atomic_write_json(SELECTION, meta)
    log(f"select: {n_cards} cards scanned, {len(items)} eligible (window_ok {len(items) - len(short_ids)}, "
        f"window_short {len(short_ids)}) -> {os.path.relpath(SELECTION, REPO)} in {round(time.time() - t0, 1)} s")
    return meta


def load_selection(force_reselect: bool = False) -> dict:
    if force_reselect or not os.path.exists(SELECTION):
        return cmd_select(None)
    return json.load(open(SELECTION))


# --------------------------------------------------------------------------- llama-server
class LLMError(Exception):
    pass


class Server:
    def __init__(self, port: int = 8092, ctx: int = 32768, threads: int = 6, ncmoe: int = 8):
        self.port, self.ctx, self.threads, self.ncmoe = port, ctx, threads, ncmoe
        self.proc = None
        self.owned = False

    def cmd(self) -> list[str]:
        return [LLAMA_BIN, "-m", GGUF, "--ple", PLE, "--host", "127.0.0.1", "--port", str(self.port),
                "-ngl", "99", "-np", "1", "-c", str(self.ctx), "-ctk", "q4_0", "-ctv", "q4_0",
                "--cache-ram", "0", "--jinja", "--reasoning-effort", "low", "--no-warmup",
                "-t", str(self.threads), "-b", "512", "-ub", "256", "-ncmoe", str(self.ncmoe)]

    def recipe(self) -> str:
        return RECIPE.format(port=self.port, ctx=self.ctx, threads=self.threads, ncmoe=self.ncmoe)

    def health(self, timeout: float = 4.0) -> bool:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{self.port}/health", timeout=timeout) as r:
                d = json.load(r)
            return d.get("status") in ("ok", "no slot available")
        except Exception:
            return False

    def start(self) -> None:
        if not os.path.exists(GGUF) or not os.path.exists(PLE):
            raise RuntimeError(f"model files missing: {GGUF} / {PLE}")
        os.makedirs(ROOT, exist_ok=True)
        logf = open(SERVER_LOG, "ab")
        logf.write(f"\n=== {_now()} start: {' '.join(self.cmd())}\n".encode())
        logf.flush()
        self.proc = subprocess.Popen(self.cmd(), stdin=subprocess.DEVNULL, stdout=logf,
                                     stderr=subprocess.STDOUT, start_new_session=True)
        logf.close()
        self.owned = True
        with open(SERVER_PID, "w") as f:
            f.write(f"{self.proc.pid}\n")
        log(f"server: starting pid {self.proc.pid} ctx {self.ctx} port {self.port} ({self.recipe()})")
        t0 = time.time()
        while time.time() - t0 < 700:
            if self.proc.poll() is not None:
                raise RuntimeError(f"llama-server exited rc={self.proc.returncode} (see {SERVER_LOG})")
            if self.health():
                log(f"server: healthy after {round(time.time() - t0, 1)} s")
                return
            time.sleep(2.0)
        raise RuntimeError("llama-server not healthy after 700 s")

    def stop(self) -> None:
        if self.proc is not None and self.proc.poll() is None:
            log(f"server: stopping pid {self.proc.pid}")
            self.proc.terminate()
            try:
                self.proc.wait(timeout=45)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(timeout=15)
            log("server: stopped")
        self.proc = None
        try:
            os.remove(SERVER_PID)
        except OSError:
            pass

    def ensure(self) -> None:
        if self.health():
            if self.proc is None:
                log(f"server: reusing an already-running llama-server on port {self.port} (not managed)")
            return
        if self.proc is not None:
            self.stop()
        try:
            self.start()
        except RuntimeError as e:
            if self.ctx > 16384:
                log(f"server: start failed at ctx {self.ctx} ({e}); retrying at ctx 16384")
                self.ctx = 16384
                self.start()
            else:
                raise

    def restart(self) -> None:
        self.stop()
        try:
            self.start()
        except RuntimeError as e:
            if self.ctx > 16384:
                log(f"server: restart failed at ctx {self.ctx} ({e}); retrying at ctx 16384")
                self.ctx = 16384
                self.start()
            else:
                raise


def llm(prompt: str, n_predict: int, schema: dict, port: int, timeout: int = 900) -> tuple[str, dict]:
    body = {"prompt": prompt, "n_predict": n_predict, "temperature": 0, "top_k": 1, "seed": 42,
            "cache_prompt": False, "stop": ["<|im_end|>"], "json_schema": schema}
    req = urllib.request.Request(f"http://127.0.0.1:{port}/completion", data=json.dumps(body).encode(),
                                 headers={"Content-Type": "application/json"})
    t0 = time.perf_counter()
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            d = json.load(r)
    except Exception as e:  # URLError, timeout, HTTPError, JSON error
        raise LLMError(f"{type(e).__name__}: {str(e)[:200]}") from e
    wall = round(time.perf_counter() - t0, 2)
    tim = d.get("timings") or {}
    return d.get("content", ""), {
        "wall_s": wall, "n_prompt": d.get("tokens_evaluated"), "n_out": d.get("tokens_predicted"),
        "prompt_per_s": round(tim.get("prompt_per_second", 0), 1) if tim else None,
        "pred_per_s": round(tim.get("predicted_per_second", 0), 1) if tim else None,
        "stop_type": d.get("stop_type"),
    }


# --------------------------------------------------------------------------- record building
def build_item(sel: dict, cap: int | None, feed: str = "flat") -> tuple[dict, str]:
    """The 2-R68 prompt item: 12k document window + structured fields, target words.

    feed="plan" replaces the flat window with the ctxplan-v1/card.description context plan
    (protocol 26 §4b/§4d): item["context_text"] = assembled fed blocks,
    item["document"] = evidence text (the gate's support anchor), item["context_plan"] = the plan.
    """
    p = os.path.join(REPO, sel["card_path"])
    c = json.load(open(p))
    snap, prog = sel["snapshot"], sel["program"]
    w = AN.doc_window_text(c, snap, prog)
    q = (w.get("quote") or "")[:AN.WINDOW_CHARS]
    target = target_for(sel["available_words"], cap)
    item = {
        "item_id": sel["item_id"], "kind": KIND,
        "subject": {"type": "program", "id": f"prog:{prog}", "program": prog, "host": snap},
        "snapshot": snap, "family": sel["family"], "host": snap, "program": prog,
        "fields": {"name": prog, "family": sel["family"], "n_options": sel["n_options"],
                   "available_words": sel["available_words"]},
        "anchor": {"kind": "document-window", "file": w.get("file"), "how": w.get("how"),
                   "quote": q[:400], "chars": len(q), "chars_full": w.get("chars_full")},
        "document": q,
        "evidence": [{"kind": "document-window", "file": w.get("file"), "quote": q[:300]}],
        "min": MIN_WORDS, "target": target, "max": MAX_WORDS,
    }
    if feed == "plan":
        plan = CTX.build(KIND, {"card": c, "snap": snap, "program": prog, "family": sel["family"],
                                "document": q}, CTX.connect())
        if not plan["main"]["included"]:
            raise ValueError(f"context plan has an empty main block for {prog} — not producible")
        item["context_plan"] = plan
        item["context_text"] = CTX.assemble_for_produce(plan)
        item["document"] = CTX.evidence_for_produce(plan)
        item["anchor"].update({"quote": plan["main"]["text"][:400], "kind": "context-plan-main",
                               "block": plan["main"]["id"], "chars": plan["main"]["chars"],
                               "plan_id": plan["plan_id"]})
    extractive = (((c.get("description") or {}).get("value") or {}).get("text") or "").strip()
    return item, extractive


def cut_to_cap(text: str, max_words: int = MAX_WORDS) -> str:
    """Protocol 26 §3.1 deterministic sentence-boundary cut: keep sentences while the word count fits."""
    sents = G.split_sentences(text)
    kept, w = [], 0
    for s in sents:
        ws = len(s.split())
        if kept and w + ws > max_words:
            break
        kept.append(s)
        w += ws
    return " ".join(kept).strip()


def gate_into(rec: dict, text: str, floors: dict, peers, variant: str) -> dict:
    r = dict(rec)
    r["text"] = text
    res = G.gate_record(r, floors=floors, peers=peers, variant=variant)
    r["gate"] = res["gate"]
    r["metrics"] = res["metrics"]
    r["aspects"] = res["aspects"]
    r["floor"] = res["floor"]
    r["text_sha256"] = G.text_hash(text)
    st = res["gate"]["status"]
    r["review"] = {"status": "auto-accepted" if st in ("pass", "below_floor") else "needs_review",
                   "by": f"lingual/gate.py:{variant}", "at": _now()[:10]}
    return r


def base_record(item: dict, release_id: str) -> dict:
    return {
        "record_id": PP.record_id_for(item),
        "kind": KIND,
        "subject": item["subject"],
        "snapshot": item["snapshot"],
        "lang": "en",
        "anchor": {k: item["anchor"].get(k) for k in ("kind", "file", "how", "chars", "chars_full")
                   if item["anchor"].get(k) is not None},
        "evidence": item["evidence"],
        "fields": item["fields"],
        "document": item["document"],
        "family": item["family"],
        "release": {"id": release_id, "built_at": None, "supersedes": None},
    }


def tiny_gate(res: dict) -> dict:
    return {"gate": {"rule_version": res["gate"]["rule_version"], "pass": res["gate"]["pass"],
                     "status": res["gate"]["status"], "failures": res["gate"]["failures"]},
            "metrics": {k: res["metrics"][k] for k in ("words", "mean_sentence_support", "invented_terms",
                                                       "literal_support")}}


def produce_record(item: dict, extractive: str, release_id: str, out: str, tim: dict, floors: dict,
                   peers, variant: str, prompt: dict, cap: int | None, recipe: str) -> tuple[dict, dict]:
    """Gate the synth text (cut at the cap when above), else fall back to the extractive text."""
    base = base_record(item, release_id)
    base["anchor"]["quote"] = (item["anchor"]["quote"] or "")[:400]
    d = PP.parse_json(out)
    parsed = bool(d)
    synth_text = (d["text"].strip() if parsed else "") or ""
    wb = len(synth_text.split())
    cut = False
    res = gate_into(base, synth_text, floors, peers, variant) if synth_text else None
    if res is not None and res["gate"]["rules"]["G-L1"]["above_cap"]:
        c = cut_to_cap(synth_text, MAX_WORDS)
        if c and c != synth_text:
            res = gate_into(base, c, floors, peers, variant)
            cut = True
    status = res["gate"]["status"] if res is not None else "empty"
    words = res["metrics"]["words"] if res is not None else 0
    accept_synth = res is not None and (status == "pass" or (status == "below_floor" and words > 0))
    synth_run = {
        "model": MODEL, "recipe": recipe, "prompt_id": prompt["prompt_id"],
        "params": {"temperature": 0, "top_k": 1, "seed": 42}, "n_predict": N_PREDICT,
        "target": item["target"], "attempts": 1, "parsed": parsed, "latency_s": tim["wall_s"],
        "tokens": {"prompt": tim["n_prompt"], "out": tim["n_out"]}, "pred_per_s": tim["pred_per_s"],
        "stop_type": tim["stop_type"],
        "cut": {"applied": cut, "words_before": wb, "words_after": words},
    }
    if accept_synth:
        rec = res
        rec["producer"] = dict(method="synth", **synth_run)
        return rec, {"fallback": False, "cut": cut, "synth_status": status}
    # ---- fallback: extractive text with the rejected synth's gate.failures recorded (protocol 26 §5)
    synth_block = None
    if res is not None:
        synth_block = dict(tiny_gate(res))
        synth_block["text_sha256"] = res["text_sha256"]
        synth_block["text_head"] = (res["text"] or "")[:400]
    reason = "empty_reply" if not parsed else ("empty_text" if not synth_text else "gate_rejected")
    ext = extractive or ""
    cut_ext = False
    if ext and len(ext.split()) > MAX_WORDS:
        ext = cut_to_cap(ext, MAX_WORDS)
        cut_ext = True
    if ext:
        rec = gate_into(base, ext, floors, peers, variant)
        rec["producer"] = {
            "method": "extracted", "model": None, "recipe": None, "prompt_id": None,
            "fallback": {"from": "synth", "reason": reason, "model": MODEL,
                         "prompt_id": prompt["prompt_id"], "attempted": True,
                         "gate_failures": (res["gate"]["failures"] if res else []),
                         "synth_words": wb,
                         "synth_support": (res["metrics"]["mean_sentence_support"] if res else None),
                         "synth_sha256": (res["text_sha256"] if res else None),
                         "latency_s": tim["wall_s"], "cut": {"applied": cut}},
            "synth_run": synth_run, "extractive_cut": cut_ext,
        }
    else:
        rec = res if res is not None else gate_into(base, "", floors, peers, variant)
        rec["producer"] = dict(method="synth", **synth_run)
        rec["producer"]["fallback"] = {"from": "synth", "reason": reason + "; no extractive text",
                                       "gate_failures": (res["gate"]["failures"] if res else [])}
    if synth_block is not None:
        rec["synth"] = synth_block
    return rec, {"fallback": True, "cut": cut, "synth_status": status, "reason": reason}


# --------------------------------------------------------------------------- state
def state_path(release_id: str) -> str:
    return STATE


def load_state(release_id: str) -> dict:
    if os.path.exists(STATE):
        st = json.load(open(STATE))
        if st.get("release_id") == release_id:
            return st
        log(f"state: existing state.json is for release {st.get('release_id')}; starting fresh state for {release_id}")
    return {"schema": "lingual-card-produce-state-v1", "release_id": release_id, "gate_version": None,
            "done": [], "counts": {}, "checkpoint": None, "updated": None, "last_id": None, "runs": []}


def save_state(state: dict, records_file: str, selection_counts: dict, variant: str, checkpoint: int) -> None:
    state["gate_version"] = variant
    state["records_file"] = os.path.relpath(records_file, REPO)
    state["selection"] = os.path.relpath(SELECTION, REPO)
    state["selection_counts"] = selection_counts
    state["checkpoint"] = checkpoint
    state["updated"] = _now()
    atomic_write_json(STATE, state)


def done_ids(records_file: str) -> list[str]:
    if not os.path.exists(records_file):
        return []
    out = []
    for line in open(records_file):
        line = line.strip()
        if not line:
            continue
        try:
            out.append(json.loads(line)["record_id"])
        except Exception:
            continue
    return out


def recount(state: dict, records_file: str) -> dict:
    """Aggregate the counts from the release JSONL (authoritative) into the state."""
    c = collections.Counter()
    fb = 0
    cut = 0
    ids = []
    if os.path.exists(records_file):
        for line in open(records_file):
            line = line.strip()
            if not line:
                continue
            try:
                r = json.loads(line)
            except Exception:
                continue
            ids.append(r.get("record_id"))
            st = (r.get("gate") or {}).get("status")
            c[st] += 1
            p = r.get("producer") or {}
            if p.get("method") == "extracted":
                fb += 1
            if (p.get("cut") or {}).get("applied"):
                cut += 1
    state["done"] = ids
    state["counts"] = {"done": len(ids), "pass": c.get("pass", 0), "below_floor": c.get("below_floor", 0),
                       "rejected": c.get("rejected", 0), "fallback_extractive": fb, "cut": cut}
    return state["counts"]


# --------------------------------------------------------------------------- produce
STOP = {"flag": False}


def _on_signal(signum, frame):
    STOP["flag"] = True
    log(f"signal {signum}: will stop after the current record")


def cmd_produce(args) -> dict:
    floors = G.load_floors()
    feed = getattr(args, "feed", "flat")
    prompt = PP.load_prompt(KIND, PROMPT_FILE_PLAN if feed == "plan" else PROMPT_FILE)
    sel = load_selection(args.reselect)
    items = sel["items"]
    state = load_state(args.release)
    release_id = args.release
    rdir = os.path.join(REPO, "data", "lingual", "releases", release_id)
    records_file = os.path.join(rdir, "records", ST.record_file_name(KIND))
    os.makedirs(os.path.dirname(records_file), exist_ok=True)
    os.makedirs(ROOT, exist_ok=True)
    variant = args.variant
    done = set(done_ids(records_file)) | set(state.get("done") or [])
    todo = [x for x in items if PP.record_id_for({"snapshot": x["snapshot"], "subject": {"id": f"prog:{x['program']}"},
                                                  "kind": KIND}) not in done]
    log(f"produce: release {release_id} feed {feed} gate {variant} | selection {len(items)} | done {len(done)} | todo {len(todo)}")
    if args.limit:
        todo = todo[:args.limit]

    # dry run: build the prompts only, no server, no writes
    if args.dry_run:
        log(f"dry-run: {len(todo)} item(s), prompt {prompt['prompt_id']}, records -> {os.path.relpath(records_file, REPO)}")
        for x in todo[:max(1, args.limit or 3)]:
            item, ext = build_item(x, args.target_cap, feed)
            system, user = PP.build_prompt(item, prompt)
            chat = PP.build_chat(system, user, "ultra")
            log(f"dry-run: {x['item_id']} aw={x['available_words']} window_words={x['window_words']} "
                f"n_options={x['n_options']} target={item['target']} extractive_words={len(ext.split())} "
                f"prompt_chars={len(chat)} window_short={x['window_short']}")
            log("dry-run user prompt head: " + user[:300].replace("\n", " | "))
        return {"dry_run": True, "todo": len(todo), "sample": todo[:max(1, args.limit or 3)]}

    # peer index over the accepted texts already on disk (G-L5)
    peers = G.DuplicateIndex()
    if os.path.exists(records_file):
        for line in open(records_file):
            line = line.strip()
            if not line:
                continue
            try:
                r = json.loads(line)
            except Exception:
                continue
            peers.add(r.get("record_id") or "", r.get("text"))
    log(f"gate: peer index built from {len(peers.rows)} records")

    server = Server(port=args.port, ctx=args.ctx, threads=args.threads, ncmoe=args.ncmoe)
    if args.no_start_server:
        if not server.health():
            raise SystemExit(f"no llama-server on port {args.port} (--no-start-server)")
        log(f"server: using external llama-server on port {args.port}")
    else:
        server.ensure()
    recipe = PRODUCER_RECIPE.format(ctx=server.ctx, ncmoe=server.ncmoe)
    state.setdefault("runs", []).append({"started": _now(), "todo": len(todo), "limit": args.limit,
                                         "variant": variant, "ctx": server.ctx, "port": args.port})
    counts = recount(state, records_file)
    save_state(state, records_file, sel["counts"], variant, args.checkpoint)
    signal.signal(signal.SIGTERM, _on_signal)
    signal.signal(signal.SIGINT, _on_signal)

    t_run = time.time()
    n_this = since_ck = 0
    server_restarts = 0
    try:
        for i, x in enumerate(todo, 1):
            if STOP["flag"]:
                break
            t0 = time.time()
            try:
                item, ext = build_item(x, args.target_cap, feed)
                system, user = PP.build_prompt(item, prompt)
                chat = PP.build_chat(system, user, "ultra")
            except Exception as e:
                log(f"ERR build {x['item_id']}: {type(e).__name__}: {str(e)[:200]}")
                append_line(ERRORS, {"ts": _now(), "item_id": x["item_id"], "stage": "build", "error": repr(e)[:300]})
                continue
            out = None
            tim = None
            llm_err = None
            for attempt in (1, 2):
                if not server.health():
                    log(f"server: unhealthy before {x['item_id']}; restarting")
                    server.restart()
                    server_restarts += 1
                    recipe = PRODUCER_RECIPE.format(ctx=server.ctx, ncmoe=server.ncmoe)
                try:
                    out, tim = llm(chat, N_PREDICT, PP.schema_for(KIND), port=args.port, timeout=args.timeout)
                    llm_err = None
                    break
                except LLMError as e:
                    llm_err = e
                    log(f"WARN llm {x['item_id']} attempt {attempt}: {str(e)[:160]}")
                    append_line(ERRORS, {"ts": _now(), "item_id": x["item_id"], "stage": "llm",
                                         "attempt": attempt, "error": str(e)[:300]})
                    if args.no_start_server:
                        break
                    try:
                        server.restart()
                        server_restarts += 1
                        recipe = PRODUCER_RECIPE.format(ctx=server.ctx, ncmoe=server.ncmoe)
                    except Exception as e2:
                        log(f"ERR server restart: {type(e2).__name__}: {str(e2)[:200]}")
                        break
            if out is None:
                log(f"ERR {x['item_id']}: llm failed after restart ({llm_err}); left unproduced (resume retries)")
                continue
            try:
                rec, info = produce_record(item, ext, release_id, out, tim, floors, peers, variant, prompt,
                                           args.target_cap, recipe)
            except Exception as e:
                log(f"ERR gate {x['item_id']}: {type(e).__name__}: {str(e)[:200]}")
                append_line(ERRORS, {"ts": _now(), "item_id": x["item_id"], "stage": "gate", "error": repr(e)[:300]})
                continue

            secs = round(time.time() - t0, 1)
            if item.get("context_plan") is not None:
                rec["context"] = CTX.context_record(item["context_plan"])   # protocol 26 §4d D6
            rec["produce"] = {"item_id": x["item_id"], "window_words": x["window_words"],
                              "window_short": x["window_short"], "prompt_chars": len(chat),
                              "target": item["target"], "llm_wall_s": tim["wall_s"], "secs": secs,
                              "parsed": info.get("synth_status") != "empty", "feed": feed,
                              "fallback": info["fallback"], "cut": info["cut"]}
            if info["fallback"]:
                rec.setdefault("producer", {})["fallback"] = dict(rec["producer"].get("fallback") or {},
                                                                  reason=info.get("reason"))
            # append atomically: one line per record (protocol 26 §2 asset)
            append_line(records_file, rec)
            append_line(ATTEMPTS, {"ts": _now(), "record_id": rec["record_id"], "item_id": x["item_id"],
                                   "parsed": bool(PP.parse_json(out)), "text": (out or "")[:20000],
                                   "timing": tim, "final_method": rec["producer"]["method"],
                                   "gate": {"status": rec["gate"]["status"], "failures": rec["gate"]["failures"]},
                                   "synth": rec.get("synth")})
            peers.add(rec["record_id"], rec.get("text"))
            m = rec["metrics"]
            row = {"ts": _now(), "item_id": x["item_id"], "record_id": rec["record_id"],
                   "words": m["words"], "support": m["mean_sentence_support"], "gate": rec["gate"]["status"],
                   "pass": rec["gate"]["pass"], "fallback": rec["producer"]["method"] == "extracted",
                   "cut": bool((rec["producer"].get("cut") or {}).get("applied")), "secs": secs,
                   "llm_s": tim["wall_s"], "n_prompt": tim["n_prompt"], "n_out": tim["n_out"],
                   "pred_per_s": tim["pred_per_s"], "failures": rec["gate"]["failures"]}
            append_line(PROGRESS, row)
            n_this += 1
            since_ck += 1
            c = state["counts"]
            c["done"] = c.get("done", 0) + 1
            c[rec["gate"]["status"]] = c.get(rec["gate"]["status"], 0) + 1
            if row["fallback"]:
                c["fallback_extractive"] = c.get("fallback_extractive", 0) + 1
            if row["cut"]:
                c["cut"] = c.get("cut", 0) + 1
            state["last_id"] = rec["record_id"]
            try:
                done_n = len(done) + n_this
                total = len(sel["items"])
                eta_h = ((total - done_n) * (time.time() - t_run) / n_this / 3600.0) if n_this else None
                log(f"[{done_n}/{total}] {x['item_id']:<46} words={m['words']:<4} sup={m['mean_sentence_support']} "
                    f"gate={rec['gate']['status']:<11} fb={int(row['fallback'])} cut={int(row['cut'])} "
                    f"secs={secs}" + (f" eta={eta_h:.1f}h" if eta_h is not None else "") +
                    (f" {';'.join(rec['gate']['failures'])[:60]}" if rec["gate"]["failures"] else ""))
            except Exception:
                pass
            if since_ck >= args.checkpoint:
                state["runs"][-1]["produced"] = n_this
                save_state(state, records_file, sel["counts"], variant, args.checkpoint)
                log(f"checkpoint: {n_this} produced this run, state saved")
                since_ck = 0
    finally:
        state["runs"][-1]["ended"] = _now()
        state["runs"][-1]["produced"] = n_this
        state["runs"][-1]["secs"] = round(time.time() - t_run, 1)
        state["runs"][-1]["server_restarts"] = server_restarts
        recount(state, records_file)
        save_state(state, records_file, sel["counts"], variant, args.checkpoint)
        if not args.keep_server and not args.no_start_server:
            server.stop()
    wall = round(time.time() - t_run, 1)
    summary = {"release": release_id, "produced_this_run": n_this, "todo": len(todo), "wall_s": wall,
               "secs_mean": round(wall / n_this, 1) if n_this else None, "server_restarts": server_restarts,
               "state_counts": state["counts"]}
    log("produce done: " + json.dumps(summary))
    return summary


# --------------------------------------------------------------------------- manifest
def cmd_manifest(args) -> dict:
    """Rebuild the release dir (manifest, gate-report, release.json, floors snapshot, index.sqlite)
    from the appended records, re-gating with store.build_release, and sync state.json."""
    sel = load_selection(False)
    state = json.load(open(STATE)) if os.path.exists(STATE) else {"release_id": args.release}
    release_id = args.release or state["release_id"]
    rdir = os.path.join(REPO, "data", "lingual", "releases", release_id)
    records_file = os.path.join(rdir, "records", ST.record_file_name(KIND))
    if not os.path.exists(records_file):
        raise SystemExit(f"no records at {records_file}")
    rows = [json.loads(l) for l in open(records_file) if l.strip()]
    before = collections.Counter((r.get("gate") or {}).get("status") for r in rows)
    prompt = PP.load_prompt(KIND)
    res = ST.build_release(rows, release_id, variant=args.variant,
                           producer={"method": "mixed", "model": MODEL,
                                     "recipe": PRODUCER_RECIPE.format(ctx=args.ctx, ncmoe=args.ncmoe)},
                           supersedes=args.supersedes, update_current=False,
                           prompt_versions={KIND: prompt["prompt_id"]})
    after = collections.Counter(res["gate_report"]["counts"]["by_status"])
    delta = {k: after.get(k, 0) - before.get(k, 0) for k in sorted(set(before) | set(after))}
    state["counts"] = {"done": len(rows), "pass": after.get("pass", 0), "below_floor": after.get("below_floor", 0),
                       "rejected": after.get("rejected", 0),
                       "fallback_extractive": sum(1 for r in rows if (r.get("producer") or {}).get("method") == "extracted"),
                       "cut": sum(1 for r in rows if ((r.get("producer") or {}).get("cut") or {}).get("applied"))}
    state["manifest"] = {"built_at": res["release"]["built_at"], "manifest_sha256": res["release"]["manifest_sha256"],
                         "gate_version": args.variant, "status_delta": delta, "counts": res["release"]["counts"]}
    state["done"] = done_ids(records_file)
    state["updated"] = _now()
    atomic_write_json(STATE, state)
    log("manifest: " + json.dumps({"release": release_id, "dir": os.path.relpath(res["dir"], REPO),
                                   "counts": res["release"]["counts"],
                                   "manifest_sha256": res["release"]["manifest_sha256"],
                                   "status_delta_vs_produce_time": delta}))
    return res


def cmd_status(args) -> dict:
    state = json.load(open(STATE)) if os.path.exists(STATE) else {}
    out = {"state": {k: state.get(k) for k in ("release_id", "gate_version", "updated", "last_id", "counts",
                                               "selection_counts", "manifest") if k in state},
           "runs": (state.get("runs") or [])[-3:]}
    if os.path.exists(PROGRESS):
        lines = open(PROGRESS).read().strip().splitlines()
        out["progress_lines"] = len(lines)
        out["last_progress"] = json.loads(lines[-1]) if lines else None
    if os.path.exists(ERRORS):
        out["errors"] = len(open(ERRORS).read().strip().splitlines())
    if os.path.exists(SERVER_PID):
        out["server_pid_file"] = open(SERVER_PID).read().strip()
    print(json.dumps(out, indent=1))
    return out


def main():
    ap = argparse.ArgumentParser(description="2-R70 resumable ultra produce driver for card.description")
    sub = ap.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("select")
    s.add_argument("--force", action="store_true")
    p = sub.add_parser("produce")
    p.add_argument("--release", default=DEFAULT_RELEASE)
    p.add_argument("--limit", type=int, default=0)
    p.add_argument("--dry-run", action="store_true")
    p.add_argument("--reselect", action="store_true")
    p.add_argument("--variant", default="ling-gate-v1.1", choices=list(G.GATE_VERSIONS))
    p.add_argument("--feed", default="flat", choices=["flat", "plan"],
                   help="flat = the 12k document window (P-desc-card-v1); plan = ctxplan-v1 blocks (P-desc-card-v3)")
    p.add_argument("--checkpoint", type=int, default=25)
    p.add_argument("--port", type=int, default=8092)
    p.add_argument("--ctx", type=int, default=32768)
    p.add_argument("--threads", type=int, default=6)
    p.add_argument("--ncmoe", type=int, default=8)
    p.add_argument("--timeout", type=int, default=900)
    p.add_argument("--target-cap", type=int, default=800,
                   help="cap the prompt target at this many words (2-R68 §4.1: target = min(band, 800))")
    p.add_argument("--no-target-cap", dest="target_cap", action="store_true", help="use the band target as is")
    p.add_argument("--no-start-server", action="store_true")
    p.add_argument("--keep-server", action="store_true")
    m = sub.add_parser("manifest")
    m.add_argument("--release", default=None)
    m.add_argument("--variant", default="ling-gate-v1.1", choices=list(G.GATE_VERSIONS))
    m.add_argument("--supersedes", default="2026-12-26.2")
    m.add_argument("--ctx", type=int, default=32768)
    m.add_argument("--ncmoe", type=int, default=8)
    sub.add_parser("status")
    a = ap.parse_args()
    if a.cmd == "select":
        if a.force:
            cmd_select(a)
        else:
            meta = load_selection(False)
            print(json.dumps({k: meta[k] for k in ("rule", "counts", "by_family")}, indent=1))
    elif a.cmd == "produce":
        if a.target_cap is True:      # --no-target-cap
            a.target_cap = None
        cmd_produce(a)
    elif a.cmd == "manifest":
        cmd_manifest(a)
    elif a.cmd == "status":
        cmd_status(a)


if __name__ == "__main__":
    main()
