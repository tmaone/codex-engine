#!/usr/bin/env python3
"""P6 — mlx-lm LoRA adapter -> PEFT-format adapter directory (for convert_lora_to_gguf.py).

mlx-lm 0.32.2 stores a LoRA layer as
    lora_a: (input_dims, r)     lora_b: (r, output_dims)
    y = x @ lora_a @ lora_b    (times `scale`)
and saves them under keys  language_model.model.layers.N.<module>.lora_a|.lora_b .
PEFT stores
    lora_A.weight: (r, in)      lora_B.weight: (out, r),  y = x @ A.T @ B.T, weight += (alpha/r) * B @ A
so the conversion is:
    lora_A = lora_a.T,  lora_B = lora_b.T,  lora_alpha = scale * r
and the key becomes  base_model.model.model.layers.N.<module>.lora_A.weight  (the
`language_model.` wrapper prefix is dropped: the text model is `Qwen3_5ForCausalLM`-shaped).

Usage: P6-mlx-to-peft.py <mlx_adapter_dir> <peft_out_dir>
"""
import json
import sys
from pathlib import Path

from safetensors import safe_open
from safetensors.torch import save_file
import torch


def main():
    src = Path(sys.argv[1])
    dst = Path(sys.argv[2])
    dst.mkdir(parents=True, exist_ok=True)
    cfg = json.loads((src / "adapter_config.json").read_text())
    r = int(cfg["lora_parameters"]["rank"])
    scale = float(cfg["lora_parameters"]["scale"])

    tensors, modules = {}, set()
    with safe_open(src / "adapters.safetensors", framework="torch") as f:
        keys = list(f.keys())
        for k in keys:
            t = f.get_tensor(k)
            if k.endswith(".lora_a"):
                base = k[: -len(".lora_a")]
                tensors[base] = [t.float(), None]
            elif k.endswith(".lora_b"):
                base = k[: -len(".lora_b")]
                tensors.setdefault(base, [None, None])[1] = t.float()
            else:
                raise SystemExit(f"unexpected key {k}")

    out = {}
    for base, (a, b) in tensors.items():
        assert a is not None and b is not None, base
        assert a.shape[1] == r and b.shape[0] == r, (base, a.shape, b.shape)  # (in, r) and (r, out)
        mod = base.split(".")[-1]
        modules.add(mod)
        name = base
        if name.startswith("language_model."):
            name = name[len("language_model."):]
        name = "base_model.model." + name
        out[name + ".lora_A.weight"] = a.T.contiguous()
        out[name + ".lora_B.weight"] = b.T.contiguous()

    save_file(out, str(dst / "adapter_model.safetensors"), metadata={"format": "pt"})
    peft_cfg = {
        "peft_type": "LORA",
        "task_type": "CAUSAL_LM",
        "base_model_name_or_path": cfg.get("model"),
        "r": r,
        "lora_alpha": scale * r,
        "lora_dropout": 0.0,
        "bias": "none",
        "fan_in_fan_out": False,
        "target_modules": sorted(modules),
        "mlx_scale": scale,
        "note": "mlx scale (alpha/r) = %s -> PEFT lora_alpha = scale*r = %s" % (scale, scale * r),
    }
    (dst / "adapter_config.json").write_text(json.dumps(peft_cfg, indent=2))
    print(json.dumps({"mlx": str(src), "peft": str(dst), "tensors_pairs": len(tensors),
                      "r": r, "lora_alpha": scale * r, "modules": sorted(modules),
                      "example": list(out)[:2]}, indent=1))


if __name__ == "__main__":
    main()
