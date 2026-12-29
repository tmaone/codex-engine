#!/usr/bin/env python3
"""neon-reviewer — the Codex Engine specification review sub-agent.

Review-only. It refuses any input outside the Codex Engine spec/review folders and talks to
OpenRouter with one fixed request shape (google/gemini-4-neon, Google AI Studio Flex pinned,
static session_id, reasoning effort high, usage included, per-stage max_tokens).

Usage:
  neon_reviewer.py audit    <chunk.md> [--output PATH] [--max-tokens N]
  neon_reviewer.py rewrite  <chunk.md> --audit <audit.md> [--output PATH] [--max-tokens N]
  neon_reviewer.py pipeline <chunk.md> [--max-tokens-audit N] [--max-tokens-rewrite N]

Stage 1 (audit) runs at max_tokens 32768, stage 2 (rewrite) at 65536 (config.json). The two
stages share the identical system prompt + chunk prefix and the same static session_id, so the
stage-2 pass can read the stage-1 prefix from OpenRouter/Gemini implicit caching.
"""
from __future__ import annotations

import argparse
import json
import os
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
CONFIG_PATH = HERE / "config.json"


class ReviewError(RuntimeError):
    pass


def load_config() -> dict:
    return json.loads(CONFIG_PATH.read_text(encoding="utf-8"))


def load_api_key(cfg: dict) -> str:
    env_name = cfg.get("api_key_env", "OPENROUTER_API_KEY")
    key = os.environ.get(env_name, "").strip()
    if key:
        return key
    for candidate in cfg.get("api_key_files", []):
        path = Path(os.path.expanduser(candidate))
        if not path.is_file():
            continue
        for raw in path.read_text(encoding="utf-8").splitlines():
            line = raw.strip()
            if line.startswith("export "):
                line = line[len("export "):].strip()
            if line.startswith(env_name + "="):
                return line.split("=", 1)[1].strip().strip('"').strip("'")
    raise ReviewError(
        f"No OpenRouter API key: set {env_name} or add it to one of {cfg.get('api_key_files')}"
    )


def prompt(cfg: dict, key: str) -> str:
    rel = cfg["prompts"][key]
    return (HERE / rel).read_text(encoding="utf-8").strip()


def guard_input(cfg: dict, path: Path) -> Path:
    resolved = path.resolve()
    try:
        rel = resolved.relative_to(REPO).as_posix()
    except ValueError:
        raise ReviewError(f"input is outside the Codex Engine repository: {resolved}")
    roots = cfg.get("allowed_input_roots", [])
    if not any(rel == root or rel.startswith(root + "/") for root in roots):
        raise ReviewError(
            f"neon-reviewer is review-only: {rel} is outside {roots}"
        )
    if not resolved.is_file():
        raise ReviewError(f"input file not found: {resolved}")
    return resolved


def build_body(cfg: dict, mode: str, messages: list[dict], max_tokens: int) -> dict:
    body = {
        "model": cfg["model"],
        "messages": messages,
        "max_tokens": max_tokens,
        "provider": cfg["provider"],
        "reasoning": cfg["reasoning"],
        "session_id": cfg["session_id"],
        "usage": cfg["usage"],
        "stream": bool(cfg.get("stream", True)),
    }
    if cfg.get("service_tier"):
        body["service_tier"] = cfg["service_tier"]
    return body


def stream_chat(cfg: dict, body: dict) -> dict:
    key = load_api_key(cfg)
    data = json.dumps(body).encode("utf-8")
    headers = {
        "Authorization": f"Bearer {key}",
        "Content-Type": "application/json",
        "HTTP-Referer": "https://github.com/tmaone/codex-engine",
        "X-Title": "codex-engine neon-reviewer",
    }
    timeout = int(cfg.get("request_timeout_s", 3600))
    last_err = None
    for attempt in range(1, 5):
        req = urllib.request.Request(cfg["endpoint"], data=data, headers=headers, method="POST")
        content_parts: list[str] = []
        meta: dict = {}
        usage = None
        finish_reason = None
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                for raw in resp:
                    line = raw.decode("utf-8", "replace").strip()
                    if not line or not line.startswith("data:"):
                        continue
                    payload = line[5:].strip()
                    if payload == "[DONE]":
                        break
                    try:
                        chunk = json.loads(payload)
                    except json.JSONDecodeError:
                        continue
                    if chunk.get("error"):
                        raise ReviewError(f"OpenRouter stream error: {chunk['error']}")
                    for k in ("id", "model", "provider", "service_tier"):
                        if chunk.get(k):
                            meta[k] = chunk[k]
                    if chunk.get("usage"):
                        usage = chunk["usage"]
                    for choice in chunk.get("choices") or []:
                        delta = choice.get("delta") or {}
                        if delta.get("content"):
                            content_parts.append(delta["content"])
                        if choice.get("finish_reason"):
                            finish_reason = choice["finish_reason"]
                        if choice.get("native_finish_reason"):
                            meta["native_finish_reason"] = choice["native_finish_reason"]
            meta["finish_reason"] = finish_reason
            meta["usage"] = usage
            meta["content"] = "".join(content_parts)
            return meta
        except urllib.error.HTTPError as exc:
            detail = exc.read().decode("utf-8", "replace")[:1000]
            last_err = f"HTTP {exc.code}: {detail}"
            if exc.code in (408, 409, 425, 429, 500, 502, 503, 504) and attempt < 4:
                wait = 5 * (3 ** (attempt - 1))
                print(f"[neon-reviewer] {last_err} — retry {attempt}/3 in {wait}s", file=sys.stderr)
                time.sleep(wait)
                continue
            raise ReviewError(last_err)
        except urllib.error.URLError as exc:
            last_err = f"network error: {exc}"
            if attempt < 4:
                wait = 5 * (3 ** (attempt - 1))
                print(f"[neon-reviewer] {last_err} — retry {attempt}/3 in {wait}s", file=sys.stderr)
                time.sleep(wait)
                continue
            raise ReviewError(last_err)
    raise ReviewError(last_err or "request failed")


def emit(out_path: Path, text: str) -> None:
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(text if text.endswith("\n") else text + "\n", encoding="utf-8")


def report(meta: dict, out_path: Path, elapsed: float) -> None:
    usage = meta.get("usage") or {}
    cached = ((usage.get("prompt_tokens_details") or {}).get("cached_tokens"))
    print(json.dumps({
        "output": str(out_path),
        "bytes": out_path.stat().st_size,
        "provider": meta.get("provider"),
        "service_tier": meta.get("service_tier"),
        "model": meta.get("model"),
        "generation_id": meta.get("id"),
        "finish_reason": meta.get("finish_reason"),
        "native_finish_reason": meta.get("native_finish_reason"),
        "prompt_tokens": usage.get("prompt_tokens"),
        "cached_tokens": cached,
        "completion_tokens": usage.get("completion_tokens"),
        "reasoning_tokens": ((usage.get("completion_tokens_details") or {}).get("reasoning_tokens")),
        "cost_usd": usage.get("cost"),
        "elapsed_s": round(elapsed, 1),
    }, indent=2))


def chunk_messages(cfg: dict, chunk_name: str, chunk_text: str) -> list[dict]:
    system = prompt(cfg, "system")
    stage1 = prompt(cfg, "audit")
    first_user = f"<!-- chunk: {chunk_name} -->\n\n{chunk_text}\n\n{stage1}"
    return [
        {"role": "system", "content": system},
        {"role": "user", "content": first_user},
    ]


def run_stage(cfg: dict, mode: str, messages: list[dict], max_tokens: int, out_path: Path) -> dict:
    body = build_body(cfg, mode, messages, max_tokens)
    started = time.monotonic()
    print(f"[neon-reviewer] {mode}: model={body['model']} max_tokens={max_tokens} "
          f"provider.order={body['provider']['order']} session_id={body['session_id']}",
          file=sys.stderr)
    meta = stream_chat(cfg, body)
    elapsed = time.monotonic() - started
    if not meta["content"].strip():
        raise ReviewError(f"{mode} returned empty content (finish_reason={meta.get('finish_reason')})")
    emit(out_path, meta["content"])
    report(meta, out_path, elapsed)
    return meta


def main() -> int:
    ap = argparse.ArgumentParser(description="neon-reviewer — Codex Engine spec review sub-agent")
    sub = ap.add_subparsers(dest="cmd", required=True)

    a = sub.add_parser("audit", help="Stage 1 audit of one chunk")
    a.add_argument("input")
    a.add_argument("--output")
    a.add_argument("--max-tokens", type=int)

    r = sub.add_parser("rewrite", help="Stage 2 rewrite of one chunk from a saved audit")
    r.add_argument("input")
    r.add_argument("--audit", required=True)
    r.add_argument("--output")
    r.add_argument("--max-tokens", type=int)

    p = sub.add_parser("pipeline", help="Stage 1 audit then Stage 2 rewrite")
    p.add_argument("input")
    p.add_argument("--max-tokens-audit", type=int)
    p.add_argument("--max-tokens-rewrite", type=int)

    args = ap.parse_args()
    cfg = load_config()
    out_dir = REPO / cfg["output_dir"]
    src = guard_input(cfg, Path(args.input))
    chunk_text = src.read_text(encoding="utf-8")
    base_msgs = chunk_messages(cfg, src.name, chunk_text)
    audit_tokens = args.max_tokens if getattr(args, "max_tokens", None) and args.cmd == "audit" \
        else cfg["modes"]["audit"]["max_tokens"]
    rewrite_tokens = args.max_tokens if getattr(args, "max_tokens", None) and args.cmd == "rewrite" \
        else cfg["modes"]["rewrite"]["max_tokens"]
    if args.cmd == "pipeline":
        audit_tokens = args.max_tokens_audit or cfg["modes"]["audit"]["max_tokens"]
        rewrite_tokens = args.max_tokens_rewrite or cfg["modes"]["rewrite"]["max_tokens"]

    if args.cmd == "audit":
        out = Path(args.output) if args.output else out_dir / f"{src.stem}.stage1-audit.md"
        run_stage(cfg, "audit", base_msgs, audit_tokens, out)
        return 0

    if args.cmd == "rewrite":
        audit_path = Path(args.audit).resolve()
        if not audit_path.is_file():
            raise ReviewError(f"audit file not found: {audit_path}")
        audit_text = audit_path.read_text(encoding="utf-8")
        msgs = base_msgs + [
            {"role": "assistant", "content": audit_text},
            {"role": "user", "content": prompt(cfg, "rewrite")},
        ]
        out = Path(args.output) if args.output else out_dir / f"{src.stem}.stage2-rewrite.md"
        run_stage(cfg, "rewrite", msgs, rewrite_tokens, out)
        return 0

    if args.cmd == "pipeline":
        audit_out = out_dir / f"{src.stem}.stage1-audit.md"
        meta1 = run_stage(cfg, "audit", base_msgs, audit_tokens, audit_out)
        msgs = base_msgs + [
            {"role": "assistant", "content": meta1["content"]},
            {"role": "user", "content": prompt(cfg, "rewrite")},
        ]
        rew_out = out_dir / f"{src.stem}.stage2-rewrite.md"
        run_stage(cfg, "rewrite", msgs, rewrite_tokens, rew_out)
        return 0

    return 2


if __name__ == "__main__":
    try:
        sys.exit(main())
    except ReviewError as exc:
        print(f"neon-reviewer: {exc}", file=sys.stderr)
        sys.exit(1)
