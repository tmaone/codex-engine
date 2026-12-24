import json, sys
p = sys.argv[1]
for l in open(p):
    r = json.loads(l)
    try:
        d = json.loads(r["text_out"]); ok = True
    except Exception:
        d = None; ok = False
    n = len(d["options"]) if ok else 0
    names = [o["name"] for o in d["options"]] if ok else []
    print(r["id"], r["kind"], r["text_source"], "valid", r["valid_json"], "stop", r["finish_reason"],
          "tok", r.get("tokens_predicted"), "lat", r["latency_s"], "opts", n, "uniq", len(set(names)),
          "subs", len(d["subcommands"]) if ok else 0)
    if ok:
        print("   summary:", d["summary"][:120])
        print("   names:", names[:12])
