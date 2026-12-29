#!/bin/bash
cd /Users/mds/.hermes/cache/scratch/closeout-P3
run() {
  kind=$1; q=$2; prov=$3; m=$4; t=$5; reps=$6; secs=$7; tag="$kind-$q-$prov"
  echo "== start $tag $(date +%H:%M:%S)"
  timeout 600 venv/bin/python -u measure.py --kind $kind --model $m --tokenizer $t --quant $q --provider $prov --reps $reps --seconds $secs --out out/$tag.json > logs/$tag.log 2>&1
  echo "exit=$? $(date +%H:%M:%S)"
  python3 -c "import json;d=json.load(open('out/$tag.json'));print({k:d.get(k) for k in ['error','load_s','session_providers','rss_preload_mib','rss_afterload_mib','rss_after_warmup_mib','steady','rss_peak_mib']}); print('lat', {k:v['median'] for k,v in d.get('latency',{}).items()})" 2>&1
}
run rerank fp32 cpu models/rerank/model.onnx models/rerank/tokenizer.json 3 22
run rerank fp32 coreml models/rerank/model.onnx models/rerank/tokenizer.json 1 22
run embed q8 cpu models/eg2/model_quantized.onnx models/eg2/tokenizer.json 3 22
run embed q8 coreml models/eg2/model_quantized.onnx models/eg2/tokenizer.json 3 22
run embed int8 cpu models/qwen3emb/model_int8.onnx models/qwen3emb/tokenizer.json 3 22
run embed int8 coreml models/qwen3emb/model_int8.onnx models/qwen3emb/tokenizer.json 3 22
echo ALLDONE
