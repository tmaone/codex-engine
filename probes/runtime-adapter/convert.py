#!/usr/bin/env python3
"""Step R (2-R38): MLX LoRA checkpoint -> PEFT -> GGUF (f16 / q8_0) for llama.cpp / the pin.

  python3 probes/runtime-adapter/convert.py <ckpt_adapters.safetensors or step dir> <out_stem>

Reuses the P6 converter (ADAPT-mlx-to-peft.py) and llama.cpp HEAD's convert_lora_to_gguf.py
(the same chain as 2-R32 / P6) with the config-only --base dir of Qwen3.5-2B.
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SURF = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
PEFT = os.path.join(SURF, "ADAPT-src", "ADAPT-mlx-to-peft.py")
SCR = "/Users/mds/.hermes/cache/scratch/adapt-E"
MLX_PY = os.path.join(SCR, ".venv", "bin", "python3")
GGUF_PY = os.path.join(SCR, "gguf-venv", "bin", "python3")
CONVERT = os.path.join(SCR, "llama.cpp", "convert_lora_to_gguf.py")
BASE_CFG = os.path.join(SCR, "base-config")


def sha(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def main():
    src, stem = sys.argv[1], sys.argv[2]
    work = stem + "_src"
    os.makedirs(work, exist_ok=True)
    ckdir = os.path.dirname(src)
    # checkpoint file + config into a mlx-style adapter dir
    if os.path.isdir(src):
        ck = os.path.join(src, "adapters.safetensors")
        cfg = os.path.join(src, "adapter_config.json")
        ckdir = src
    else:
        ck, cfg = src, os.path.join(ckdir, "adapter_config.json")
    shutil.copy(os.path.join(cfg), os.path.join(work, "adapter_config.json"))
    shutil.copy(os.path.join(ckdir, "adapter_config.json"), os.path.join(work, "adapter_config.json"))
    # rewrite "model" to the local bf16 path (informational only)
    c = json.load(open(os.path.join(work, "adapter_config.json")))
    c["model"] = "mlx-community/Qwen3.5-2B-bf16"
    json.dump(c, open(os.path.join(work, "adapter_config.json"), "w"), indent=2)
    shutil.copy(ck, os.path.join(work, "adapters.safetensors"))
    peft = stem + "_peft"
    shutil.rmtree(peft, ignore_errors=True)
    p = subprocess.run([GGUF_PY, PEFT, work, peft], capture_output=True, text=True)
    print(p.stdout[-800:], p.stderr[-800:])
    if p.returncode != 0:
        raise SystemExit("mlx->peft failed")
    out = {}
    for typ in ("f16", "q8_0"):
        gg = f"{stem}-{typ}.gguf"
        p = subprocess.run([GGUF_PY, CONVERT, "--base", BASE_CFG, "--outtype", typ, "--outfile", gg, peft],
                           capture_output=True, text=True)
        if p.returncode != 0:
            print(p.stdout[-1500:], p.stderr[-1500:])
            raise SystemExit(f"convert_lora_to_gguf {typ} failed")
        out[typ] = {"path": gg, "bytes": os.path.getsize(gg), "sha256": sha(gg)}
        print(typ, out[typ])
    json.dump(out, open(f"{stem}-sizes.json", "w"), indent=1)


if __name__ == "__main__":
    main()
