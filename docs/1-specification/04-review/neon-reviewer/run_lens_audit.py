#!/usr/bin/env python3
"""Round-14 whole-spec multi-lens audit (Stage 1) — five cached sequential passes.

Each pass sends the canonical 645,435-byte specification (five chunks concatenated in manifest
order) as the leading block of the user message, followed by that pass's lens prompt. Pass 5
additionally appends the four saved lens reports. All passes share the static session_id
"codex-spec-v2-1-round14" and the same system prompt, so the spec prefix can be read from
OpenRouter/Gemini implicit cache on every later pass.

Writes:
  docs/1-specification/04-review/out/lens1_soundness_formalism.md
  docs/1-specification/04-review/out/lens2_os_platform_traps.md
  docs/1-specification/04-review/out/lens3_concurrency_security_rust.md
  docs/1-specification/04-review/out/lens4_elevation_enablers.md
  docs/1-specification/04-review/out/lens5_master_synthesis.md
  docs/1-specification/04-review/out/lens-audit-stats.json
"""
from __future__ import annotations

import argparse
import hashlib
import json
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import neon_reviewer as nr  # noqa: E402

REVIEW = HERE.parent
OUT = REVIEW / "out"


def canonical_spec() -> tuple[bytes, dict]:
    """Concatenate the five chunks in MANIFEST.json order (the protocol's canonical block)."""
    manifest = json.loads((REVIEW / "MANIFEST.json").read_text(encoding="utf-8"))
    parts = []
    for entry in manifest["files"]:
        data = (REVIEW / entry["name"]).read_bytes()
        if hashlib.sha256(data).hexdigest() != entry["sha256"]:
            raise SystemExit(f"chunk {entry['name']} sha256 does not match MANIFEST.json")
        parts.append(data)
    data = b"".join(parts)
    if len(data) != manifest["source_bytes"]:
        raise SystemExit(f"spec reassembly size {len(data)} != {manifest['source_bytes']}")
    manifest["canonical_sha256"] = hashlib.sha256(data).hexdigest()
    return data, manifest


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--max-tokens", type=int, default=None)
    ap.add_argument("--start-pass", type=int, default=1)
    ap.add_argument("--end-pass", type=int, default=5)
    ap.add_argument("--dry-run", action="store_true")
    args = ap.parse_args()

    cfg = nr.load_config()
    lens_cfg = cfg["lens_audit"]
    max_tokens = args.max_tokens or lens_cfg["max_tokens"]
    session_id = lens_cfg["session_id"]
    OUT.mkdir(parents=True, exist_ok=True)

    spec_bytes, manifest = canonical_spec()
    spec = spec_bytes.decode("utf-8")
    system = (HERE / lens_cfg["system_prompt"]).read_text(encoding="utf-8").strip()
    passes = lens_cfg["passes"]

    print(f"[lens-audit] spec {len(spec_bytes)} bytes sha256={manifest['canonical_sha256']} "
          f"passes {args.start_pass}-{args.end_pass} max_tokens={max_tokens} "
          f"session_id={session_id}", flush=True)

    stats_path = OUT / "lens-audit-stats.json"
    stats = {"session_id": session_id, "max_tokens": max_tokens,
             "spec_sha256": manifest["canonical_sha256"], "spec_order": "MANIFEST.json chunk order", "spec_bytes": len(spec_bytes),
             "passes": []}
    if stats_path.exists():
        try:
            prev = json.loads(stats_path.read_text(encoding="utf-8"))
            if prev.get("session_id") == session_id:
                stats["passes"] = prev.get("passes", [])
        except Exception:
            pass

    results_by_n = {p["n"]: p for p in stats["passes"]}

    for p in passes:
        n = p["n"]
        if n < args.start_pass or n > args.end_pass:
            continue
        lens_prompt = (HERE / p["prompt"]).read_text(encoding="utf-8").strip()
        if n < 5:
            user = f"{spec}\n\n---\n\n{lens_prompt}"
        else:
            reports = []
            for prev in passes:
                if prev["n"] >= 5:
                    continue
                f = OUT / prev["output"]
                if not f.is_file():
                    raise SystemExit(f"pass 5 needs {f} — run passes 1-4 first")
                reports.append(
                    f"<!-- LENS {prev['n']} REPORT — {prev['output']} -->\n\n"
                    + f.read_text(encoding="utf-8").strip()
                )
            user = (f"{spec}\n\n---\n\n" + "\n\n---\n\n".join(reports) + "\n\n---\n\n" + lens_prompt)

        messages = [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ]
        if user.encode("utf-8")[:len(spec_bytes)] != spec_bytes:
            raise SystemExit(f"pass {n}: prompt does not start with the canonical spec bytes")
        body = nr.build_body(cfg, "audit", messages, max_tokens)
        body["session_id"] = session_id
        if args.dry_run:
            print(f"[lens-audit] dry-run pass {n}: prompt_chars={len(messages[1]['content'])} "
                  f"body={json.dumps({k: v for k, v in body.items() if k != 'messages'})}", flush=True)
            continue

        out_path = OUT / p["output"]
        print(f"[lens-audit] pass {n} start: prompt_chars={len(user)} -> {out_path.name}",
              flush=True)
        started = time.monotonic()
        meta = nr.stream_chat(cfg, body)
        elapsed = time.monotonic() - started
        content = meta.get("content", "")
        if not content.strip():
            raise SystemExit(f"pass {n} returned empty content (finish={meta.get('finish_reason')})")
        nr.emit(out_path, content)
        usage = meta.get("usage") or {}
        rec = {
            "pass": n,
            "output": str(out_path),
            "bytes": out_path.stat().st_size,
            "prompt_chars": len(user),
            "provider": meta.get("provider"),
            "service_tier": meta.get("service_tier"),
            "model": meta.get("model"),
            "generation_id": meta.get("id"),
            "finish_reason": meta.get("finish_reason"),
            "native_finish_reason": meta.get("native_finish_reason"),
            "prompt_tokens": usage.get("prompt_tokens"),
            "cached_tokens": (usage.get("prompt_tokens_details") or {}).get("cached_tokens"),
            "completion_tokens": usage.get("completion_tokens"),
            "reasoning_tokens": (usage.get("completion_tokens_details") or {}).get("reasoning_tokens"),
            "cost_usd": usage.get("cost"),
            "elapsed_s": round(elapsed, 1),
        }
        results_by_n[n] = rec
        stats["passes"] = [results_by_n[k] for k in sorted(results_by_n)]
        stats_path.write_text(json.dumps(stats, indent=2) + "\n", encoding="utf-8")
        print("[lens-audit] pass %d done: %s" % (n, json.dumps(rec)), flush=True)
        time.sleep(2)

    print("[lens-audit] all requested passes complete", flush=True)
    return 0


if __name__ == "__main__":
    sys.exit(main())
