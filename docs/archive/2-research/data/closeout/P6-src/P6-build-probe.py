import hashlib, json, os, subprocess
from pathlib import Path

SCR = Path("/Users/mds/.hermes/cache/scratch/closeout-P6")


def sha(p):
    h = hashlib.sha256()
    h.update(Path(p).read_bytes())
    return h.hexdigest()


def summ(path):
    d = json.load(open(path))
    return {k: v for k, v in d.items() if k != "rows"}


adapters = SCR / "adapters"
probe = {
    "probe": "P6 — R-IMPL-9 scale-up (n=200 paired eval) and the GGUF round-trip",
    "host": {
        "os": "macOS 27.3.1 arm64", "cpu": "Apple M1", "ram_gb": 16,
        "mlx_venv": "/Users/mds/.hermes/cache/scratch/codex-research-R9/.venv (mlx-lm 0.32.2, mlx 0.33.0, CPython 3.12.16)",
        "llama_cpp_cli": "1.2.0 build 13368 commit 7b923e60a (/opt/homebrew/bin)",
        "llama_cpp_cloned": "ggml-org/llama.cpp HEAD cbe12fc (2026-12-22) + worktree at 7b923e60a",
        "load_1min_training": {"min": 2.36, "median": 3.44, "max": 5.57, "n": 69},
        "load_1min_llama_eval": [2.2, 2.8],
    },
    "dataset": json.load(open(SCR / "data/manifest.json")),
    "training": {
        "config": json.load(open("/Users/mds/codex-engine/docs/2-research/data/closeout/P6-src/P6-lora.yaml")) if False else open("/Users/mds/codex-engine/docs/2-research/data/closeout/P6-src/P6-lora.yaml").read(),
        "wall_secs": 1832.98,
        "iters_completed": "150 (+~10 before SIGTERM); adapter = step-150 save",
        "samples_seen": 150,
        "epochs_of_train_set": 0.1,
        "secs_per_iter": 11.9,
        "ru_maxrss_bytes": 2361688064,
        "peak_memory_footprint_bytes": 7070781016,
        "val_loss": {"iter1": 0.559, "iter150": 0.001},
        "train_loss": {"25": 0.226, "50": 0.109, "75": 0.064, "100": 0.017, "125": 0.012, "150": 0.021},
        "batch2_probe": "RuntimeError [METAL] Command buffer execution failed: Insufficient Memory; footprint 8.54 GB",
        "adapter": {
            "dir": str(adapters),
            "files": {p.name: p.stat().st_size for p in adapters.iterdir() if p.is_file()},
            "safetensors_sha256": sha(adapters / "adapters.safetensors"),
            "trainable_params": 7215104, "trainable_pct": 0.959, "pairs": 124,
            "dtype": "F32", "layers": "8-23", "r": 16, "scale": 2.0,
            "targets_repr": ["linear_attn.{in_proj_a,in_proj_b,in_proj_qkv,in_proj_z,out_proj}",
                             "self_attn.{q,k,v,o}_proj (full-attention layers)", "mlp.{gate,up,down}_proj"],
        },
    },
    "mlx_eval": {
        "base_nothink": summ(SCR / "eval-base-nothink.json"),
        "adapted_nothink": summ(SCR / "eval-adapted-nothink.json"),
        "analysis": json.load(open(SCR / "P6-analysis.json")),
    },
    "gguf": {
        "peft_conversion": {"pairs": 124, "tensors": 248, "adapter_model_bytes": (SCR / "peft-p6/adapter_model.safetensors").stat().st_size,
                            "lora_alpha": 32.0, "script": "P6-src/P6-mlx-to-peft.py"},
        "converter_1_2_0": {"commit": "7b923e60a", "tensors": 248, "bytes": (SCR / "p6-lora-120.gguf").stat().st_size,
                            "sha256": sha(SCR / "p6-lora-120.gguf"), "outfile": "p6-lora-120.gguf"},
        "converter_head": {"commit": "cbe12fc", "tensors": 248, "bytes": (SCR / "p6-lora.gguf").stat().st_size,
                           "sha256": sha(SCR / "p6-lora.gguf"), "outfile": "p6-lora.gguf"},
        "p6_adapter_1_2_0_vs_head_byte_identical": sha(SCR / "p6-lora-120.gguf") == sha(SCR / "p6-lora.gguf"),
        "r9_adapter_both_converters_byte_identical": sha(SCR / "r9-lora-120.gguf") == sha(SCR / "r9-lora-head.gguf"),
        "base_unsloth_q4km": {"file": "/Users/mds/.hermes/cache/scratch/codex-research-R1/models/Qwen3.5-0.8B-Q4_K_M.gguf",
                              "bytes": 532517120, "tensors": 320, "names": "unmerged (attn_qkv, attn_gate, ssm_alpha, ssm_beta)"},
        "base_ggmlorg_q4_0_header": {"names": "unmerged", "checked": "first 16 MB range request, 2026-12-22"},
        "base_converted_today": {"source": "Qwen/Qwen3.5-0.8B (BF16 1,746,942,600 B)", "outfile": "base-merged-bf16.gguf",
                                 "bytes": 1557660256, "tensors": 299, "names": "merged (attn_qkv_gate, ssm_beta_alpha)"},
        "load_unsloth_base": "ok (llama-server 1.2.0 --lora, /health ok, 200 prompts served)",
        "load_merged_base_error": [l for l in open(SCR / "merged-base-lora-error.log").read().replace("\r", "\n").splitlines() if l.strip()][-8:],
        "evals": {
            "adapted_nogrammar": summ(SCR / "P6-gguf-adapted-nogrammar.json"),
            "adapted_grammar": summ(SCR / "P6-gguf-adapted-grammar.json"),
            "base_nogrammar": summ(SCR / "P6-gguf-base-nogrammar.json"),
            "base_grammar": summ(SCR / "P6-gguf-base-grammar.json") if (SCR / "P6-gguf-base-grammar.json").exists() else None,
        },
        "issue_state_2026_12_22": {"33843": "open (created 2026-12-05, comment 2026-12-07 still reproduces on master b13046)",
                                    "33869": "open, not merged",
                                    "head_code": "conversion/qwen.py::_merge_shared_input skips merge when hasattr(data,'get_lora_A_B') -> LoRA tensors keep unmerged names"},
    },
}
out = Path("/Users/mds/codex-engine/docs/2-research/data/closeout/P6-probe.json")
out.write_text(json.dumps(probe, indent=1))
print("wrote", out, out.stat().st_size)
