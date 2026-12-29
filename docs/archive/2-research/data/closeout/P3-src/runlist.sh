#!/bin/bash
cd /Users/mds/.hermes/cache/scratch/closeout-P3
run() {
  kind=$1; q=$2; prov=$3; m=$4; t=$5; tag="$kind-$q-$prov"
  echo "== start $tag $(date +%H:%M:%S)"
  timeout 480 venv/bin/python -u measure.py --kind $kind --model $m --tokenizer $t --quant $q --provider $prov --profile out/prof-$tag --out out/$tag.json > logs/$tag.log 2>&1
  echo "exit=$? $(date +%H:%M:%S)"
  python3 -c "import json;d=json.load(open('out/$tag.json'));print({k:d.get(k) for k in ['error','load_s','session_providers','rss_preload_mib','rss_afterload_mib','rss_after_warmup_mib','rss_peak_mib','steady','profile_node_events_by_provider']})" 2>&1
}
case "$1" in
 rerankfp32)
  run rerank fp32 cpu models/rerank/model.onnx models/rerank/tokenizer.json
  run rerank fp32 coreml models/rerank/model.onnx models/rerank/tokenizer.json
  ;;
 eg2)
  run embed q8 cpu models/eg2/model_quantized.onnx models/eg2/tokenizer.json
  run embed q8 coreml models/eg2/model_quantized.onnx models/eg2/tokenizer.json
  ;;
 qwen3)
  run embed int8 cpu models/qwen3emb/model_int8.onnx models/qwen3emb/tokenizer.json
  run embed int8 coreml models/qwen3emb/model_int8.onnx models/qwen3emb/tokenizer.json
  ;;
 sess)
  for m in "embed models/embed/model.onnx" "embed models/embed/model_int8.onnx" "rerank models/rerank/model_int8.onnx" "rerank models/rerank/model.onnx" "embed models/eg2/model_quantized.onnx" "embed models/qwen3emb/model_int8.onnx"; do
    set -- $m; kind=$1; path=$2; nm=$(echo $path | tr '/' '_')
    timeout 240 venv/bin/python -u sessonly.py --kind $kind --model $path --provider cpu --out out/sess-cpu-$nm.json > logs/sess-cpu-$nm.log 2>&1; echo "sess cpu $path exit=$?"; python3 -c "import json;d=json.load(open('out/sess-cpu-$nm.json'));print({k:d[k] for k in ['rss_base_mib','rss_afterload_mib','rss_after_run1_mib','rss_after_run2_mib','run2_s','load_s']})" 2>&1
  done
  ;;
esac
