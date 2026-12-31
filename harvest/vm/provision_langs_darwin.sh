#!/bin/sh
# harvest/vm/provision_langs_darwin.sh — S1: the language layer on THIS macOS host (Homebrew/CLT).
#
# Same stage files and the same in_vm_provision_langs.sh the VMs used, but run on the host with
# OWNER=brew instead of inside a VM: stages data/vm/langprov/darwin/{lang_required.txt,
# lang_optional.txt, lang_tools.txt, lang_post.txt,cfg_lang.env} from harvest/vm/devlangs.json
# (family macos-27.3) and records out/meta/dev_langs.tsv (language<TAB>tool<TAB>path<TAB>version
# <TAB>present|absent). Idempotent (meta/langprov_finished); FORCE_LANG=1 re-runs.
#
# Env: ONLY_REQUIRED=1 skips the optional brew batch (optionals are still probed and recorded
# as-found on the host). Nothing else is touched; no VMs.
set -eu
ROUND=${ROUND:-S1}
HARVEST_VM=$(cd "$(dirname "$0")" && pwd)
REPO=$(cd "$HARVEST_VM/../.." && pwd)
STAGE="$REPO/data/vm/langprov/darwin"
FAM="macos-27.3"
mkdir -p "$STAGE"

python3 - "$FAM" "$HARVEST_VM/devlangs.json" "$STAGE" "$ROUND" <<'PY'
import json, os, sys
fam, dl, stage, rnd = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
d = json.load(open(dl)); f = d["families"][fam]; langs = d["languages"]
open(os.path.join(stage, "lang_required.txt"), "w").write("\n".join(f.get("required") or []) + "\n")
open(os.path.join(stage, "lang_optional.txt"), "w").write("\n".join(f.get("optional") or []) + "\n")
rows, seen = [], set()
for lid, info in langs.items():
    for t in info.get("tools", []) + info.get("managers", []):
        if (lid, t) in seen:
            continue
        seen.add((lid, t))
        rows.append("%s\t%s" % (lid, t))
for t in d.get("extra_tools") or []:
    if ("extra", t) not in seen:
        seen.add(("extra", t))
        rows.append("extra\t%s" % t)
open(os.path.join(stage, "lang_tools.txt"), "w").write("\n".join(rows) + "\n")
open(os.path.join(stage, "lang_post.txt"), "w").write("\n".join(d.get("post") or []) + "\n")
open(os.path.join(stage, "cfg_lang.env"), "w").write(
    "FAM=%s\nOWNER=%s\nROUND=%s\n" % (fam, f.get("owner", "none"), rnd))
PY

if [ -f "$STAGE/out/meta/langprov_finished" ] && [ "${FORCE_LANG:-0}" != 1 ]; then
  echo "-- languages already captured for darwin (out/meta/langprov_finished; FORCE_LANG=1 to re-run)"
  exit 0
fi

echo "== lang provision darwin (owner=brew, round=$ROUND)"
PATH="/opt/homebrew/bin:$PATH" OUT="$STAGE/out" HARVEST_DIR="$STAGE" OWNER=brew \
  ONLY_REQUIRED="${ONLY_REQUIRED:-0}" sh "$HARVEST_VM/in_vm_provision_langs.sh"
present=$(grep -c 'present$' "$STAGE/out/meta/dev_langs.tsv" || true)
absent=$(grep -c 'absent$' "$STAGE/out/meta/dev_langs.tsv" || true)
echo "== darwin: $present present / $absent absent -> $STAGE/out/meta/dev_langs.tsv"
