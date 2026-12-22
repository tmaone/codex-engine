#!/bin/bash
cd /Users/mds/.hermes/cache/scratch/closeout-P3
go() { m=$1; kind=$2; B=$3; L=$4; tag=$5; shift 5
  timeout 240 venv/bin/python -u sessonly.py --kind $kind --model $m --provider cpu --batch $B --seq $L --out out/sess-$tag.json "$@" > logs/sess-$tag.log 2>&1
  echo "== $tag exit=$?"; python3 -c "import json;d=json.load(open('out/sess-$tag.json'));print({k:d.get(k) for k in ['rss_base_mib','load_s','rss_afterload_mib','run1_s','rss_after_run1_mib','run2_s','rss_after_run2_mib','ru_maxrss_mib','error']})" 2>&1
}
go models/embed/model.onnx embed 1 512 bge-small-fp32-default
go models/embed/model_int8.onnx embed 1 512 bge-small-int8-default
go models/embed/model_int8.onnx embed 1 512 bge-small-int8-noarena-noprepack --arena 0 --prepack 0
go models/rerank/model_int8.onnx rerank 10 108 rerank-int8-default
go models/rerank/model_int8.onnx rerank 10 108 rerank-int8-noarena-noprepack --arena 0 --prepack 0
go models/rerank/model.onnx rerank 10 108 rerank-fp32-default
go models/eg2/model_quantized.onnx embed 1 512 eg2-q8-default
go models/eg2/model_quantized.onnx embed 1 512 eg2-q8-noarena-noprepack --arena 0 --prepack 0
go models/qwen3emb/model_int8.onnx embed 1 512 qwen3-int8-default
echo SESSDONE
