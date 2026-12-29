#!/bin/sh
# harvest/vm/provision_langs.sh <canonical> — install the LANGUAGE layer inside a codex-* VM (2-R94/B6).
# The language lists come from harvest/vm/devlangs.json (spec §12.4: every language row, required
# = core + preferred, optional = the rest, plus the package-manager families). Pushes the lists +
# in_vm_provision_langs.sh into the VM, runs it as root, pulls meta/dev_langs.tsv back to
# data/vm/langprov/<canonical>/out/meta/dev_langs.tsv. The VM is left running.
# Idempotent: a host record (langprov_finished in the stage) skips; FORCE_LANG=1 re-runs.
set -eu
FAM=${1:?usage: provision_langs.sh <canonical>}
ROUND=${ROUND:-2-R94}
. "$(dirname "$0")/vmlib.sh"
vm_init
vm_ensure

STAGE="$REPO/data/vm/langprov/$FAM"
mkdir -p "$STAGE"
python3 - "$FAM" "$V/devlangs.json" "$STAGE" <<'PY'
import json, os, sys
fam, dl, stage = sys.argv[1], sys.argv[2], sys.argv[3]
d = json.load(open(dl)); f = d["families"][fam]; langs = d["languages"]
open(os.path.join(stage, "lang_required.txt"), "w").write("\n".join(f.get("required") or []) + "\n")
open(os.path.join(stage, "lang_optional.txt"), "w").write("\n".join(f.get("optional") or []) + "\n")
rows = []
seen = set()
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
    "FAM=%s\nOWNER=%s\nROUND=%s\n" % (fam, f.get("owner", "none"), os.environ.get("ROUND", "2-R94")))
PY

OWNER=$(sed -n 's/^OWNER=//p' "$STAGE/cfg_lang.env")
echo "== lang provision $FAM in $NAME owner=$OWNER (log: data/vm/langprov/$FAM/langprov.log)"
vm_sh mkdir -p "$VM_WORK"
vm_put "$V/in_vm_provision_langs.sh"
for f in lang_required.txt lang_optional.txt lang_tools.txt lang_post.txt cfg_lang.env; do
  vm_put "$STAGE/$f"
done
REMOTE_DONE=$(vm_sudo sh -c "[ -f '$VM_OUT.langprov/meta/langprov_finished' ] && echo yes || echo no" 2>/dev/null || echo no)
if [ -f "$STAGE/out/meta/langprov_finished" ] && [ "${FORCE_LANG:-0}" != 1 ]; then
  echo "-- languages already provisioned (host record present; FORCE_LANG=1 to re-run)"
else
  vm_sudo rm -rf "$VM_OUT.langprov"
  vm_sudo env OUT="$VM_OUT.langprov" HARVEST_DIR="$VM_WORK" OWNER="$OWNER" ONLY_REQUIRED="${ONLY_REQUIRED:-0}" sh "$VM_WORK/in_vm_provision_langs.sh" \
    2>&1 | tee "$STAGE/langprov.log" | tail -20
  rm -rf "$STAGE/out"
  mkdir -p "$STAGE/out/meta"
  if ! vm_pull "$VM_OUT.langprov/meta/dev_langs.tsv" "$STAGE/out/meta/dev_langs.tsv" 2>/dev/null; then
    vm_sudo cat "$VM_OUT.langprov/meta/dev_langs.tsv" >"$STAGE/out/meta/dev_langs.tsv"
  fi
  vm_sudo cat "$VM_OUT.langprov/meta/langprov_finished" >"$STAGE/out/meta/langprov_finished" 2>/dev/null || true
  for f in lang_commands.tsv lang_rc.tsv; do
    vm_sudo cat "$VM_OUT.langprov/meta/$f" >"$STAGE/out/meta/$f" 2>/dev/null || true
  done
  vm_sudo cat "$VM_OUT.langprov/langprov.log" >"$STAGE/out/langprov.full.log" 2>/dev/null || true
  vm_sudo rm -rf "$VM_OUT.langprov"
fi
echo "-- dev_langs.tsv: $(wc -l <"$STAGE/out/meta/dev_langs.tsv" 2>/dev/null || echo 0) rows ($(grep -c 'present$' "$STAGE/out/meta/dev_langs.tsv" 2>/dev/null || echo 0) present)"
