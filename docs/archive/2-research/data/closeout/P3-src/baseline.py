
import os, subprocess, sys
def rss(k): return round(int(subprocess.check_output(["ps","-o","rss=","-p",str(os.getpid())]).decode())/1024.0,1)
out={"stage":"bare python","rss":rss("")}
import numpy; out["numpy"]=rss("")
import onnxruntime as ort; out["onnxruntime"]=rss("")
print(out)
for name, p in [("embed tok", "models/embed/tokenizer.json"), ("rerank tok","models/rerank/tokenizer.json"), ("eg2 tok","models/eg2/tokenizer.json"), ("qwen3emb tok","models/qwen3emb/tokenizer.json")]:
    from tokenizers import Tokenizer
    t = Tokenizer.from_file(p)
    print(name, rss(""))
