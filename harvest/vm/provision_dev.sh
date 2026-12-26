#!/bin/sh
# harvest/vm/provision_dev.sh <canonical> — install the DEVELOPMENT frame inside a codex-* VM (2-R61a).
# The dev frame per family comes from harvest/vm/devframes.json (the 2-R48 container frames).
# The baseline protocol-32 provision already installed the baseline frame + doc packages; this
# stage adds the dev frame on top, logged (in_vm_provision_dev.sh), and pulls the record to
# data/vm/devprov/<canonical>/ (+ data/vm/devprov-<canonical>.json). The VM is left running.
set -eu
FAM=${1:?usage: provision_dev.sh <canonical>}
ROUND=${ROUND:-2-R61a}
. "$(dirname "$0")/vmlib.sh"
vm_init
vm_ensure
# robust transfers: limactl copy/scp can fail ("Connection closed") on a restarted VM whose
# ssh.config is stale — fall back to a piped `limactl shell` stream (binary-safe, sha-verified)
vm_put() {
  _rb=${2:-$(basename "$1")}
  limactl copy --backend=scp "$1" "$NAME:$VM_WORK/$_rb" >/dev/null 2>&1 && return 0
  limactl shell --tty=false "$NAME" sh -c "cat > '$VM_WORK/$_rb'" <"$1"
}
vm_tar_pull() {
  _rd=$1; _ld=$2
  vm_sudo tar -C "$_rd" -czf /tmp/codex-pull.tgz .
  mkdir -p "$_ld"; rm -f "$_ld/.pull.tgz"
  if ! vm_pull /tmp/codex-pull.tgz "$_ld/.pull.tgz" 2>/dev/null || [ ! -s "$_ld/.pull.tgz" ]; then
    limactl shell --tty=false "$NAME" sudo cat /tmp/codex-pull.tgz >"$_ld/.pull.tgz"
  fi
  tar -C "$_ld" -xzf "$_ld/.pull.tgz"
  rm -f "$_ld/.pull.tgz"
  vm_sudo rm -f /tmp/codex-pull.tgz
}

STAGE="$REPO/data/vm/devprov/$FAM"
mkdir -p "$STAGE"
python3 - "$FAM" "$V/devframes.json" "$V/pins.json" "$STAGE" "$ROUND" <<'PY'
import json, os, sys
fam, df, pf, stage, rnd = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4], sys.argv[5]
d = json.load(open(df))["families"][fam]
p = json.load(open(pf))["pins"].get(fam, {})
owner = d.get("owner") or p.get("owner") or "none"
short = d.get("family") or fam.split("-")[0]
install = list(d.get("install") or [])
tasks = list(d.get("tasks") or [])
for x in install:
    if x.startswith("@") and x[1:] not in tasks:
        tasks.append(x[1:])
plain = [x for x in install if not x.startswith("@")]
def shq(s):
    return "'" + str(s).replace("'", "") + "'"


open(os.path.join(stage, "cfg_dev.env"), "w").write(
    "FAM=%s\nSHORT=%s\nOWNER=%s\nDOCS_EXCLUDE=%s\nIMAGE=%s\nROUND=%s\n"
    % (shq(fam), shq(short), shq(owner),
       shq(d.get("docs_suppression_file") or p.get("docs_suppression_file") or ""),
       shq(d.get("image", "")), shq(rnd)))
open(os.path.join(stage, "frame_packages.txt"), "w").write(" ".join(plain) + "\n")
open(os.path.join(stage, "tasks.txt"), "w").write(" ".join(tasks) + "\n")
open(os.path.join(stage, "doc_packages.txt"), "w").write(" ".join(d.get("docs_packages") or []) + "\n")
open(os.path.join(stage, "version_packages.txt"), "w").write(" ".join(d.get("version_packages") or []) + "\n")
open(os.path.join(stage, "dev_frame.txt"), "w").write(
    "family=%s\nimage=%s\nframe=development\nmatched_with=%s\ndocs_packages=%s\nnotes=%s\n"
    "vm=codex-%s\ncanonical=%s\nsource=vm\nround=%s\nowner_db=%s\nprep_ref=%s\n"
    % (short, d.get("image", ""), " ".join(d.get("matched_with") or []),
       " ".join(d.get("docs_packages") or []), d.get("notes", ""), fam, fam, rnd, owner,
       d.get("prep_ref", "harvest/vm/devframes.json")))
PY

echo "== dev provision $FAM in $NAME (log: data/vm/devprov/$FAM/devprov.log)"
vm_sh mkdir -p "$VM_WORK"
for f in vm_common.sh in_vm_provision_dev.sh; do vm_put "$V/$f"; done
for f in cfg_dev.env frame_packages.txt tasks.txt doc_packages.txt version_packages.txt dev_frame.txt; do
  vm_put "$STAGE/$f"
done
REMOTE_DONE=$(vm_sudo sh -c "[ -f '$VM_OUT.devprov/meta/devprov_finished' ] && echo yes || echo no" 2>/dev/null || echo no)
if [ -f "$STAGE/out/meta/devprov_finished" ] && [ "${FORCE_DEV:-0}" != 1 ]; then
  echo "-- dev frame already provisioned (host record present; FORCE_DEV=1 to re-run)"
elif [ "$REMOTE_DONE" = yes ] && [ "${FORCE_DEV:-0}" != 1 ]; then
  echo "-- dev frame already provisioned in the VM (remote marker; pulling)"
  rm -rf "$STAGE/out"
  vm_tar_pull "$VM_OUT.devprov" "$STAGE/out"
else
  vm_sudo rm -rf "$VM_OUT.devprov"
  vm_sudo env OUT="$VM_OUT.devprov" HARVEST_DIR="$VM_WORK" sh "$VM_WORK/in_vm_provision_dev.sh" \
    2>&1 | tee "$STAGE/devprov.log" | tail -20
  rm -rf "$STAGE/out"
  vm_tar_pull "$VM_OUT.devprov" "$STAGE/out"
  vm_sudo rm -rf "$VM_OUT.devprov"
fi

# report: as-shipped vs added (packages and programs), commands, docs pages
python3 - "$FAM" "$REPO" "$STAGE/out" "$ROUND" <<'PY'
import json, os, sys, time
fam, repo, out, rnd = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4]
m = os.path.join(out, "meta")
def rd(p):
    try: return open(p, encoding="utf-8", errors="replace").read()
    except OSError: return ""
def tsv(p, n=None):
    rows = []
    for line in rd(p).splitlines():
        r = line.split("\t")
        rows.append(r[:n] if n else r)
    return rows
def kv(p):
    d = {}
    for line in rd(p).splitlines():
        if "=" in line:
            k, v = line.split("=", 1); d[k.strip()] = v.strip()
    return d
frame = kv(os.path.join(m, "dev_frame.txt"))
devpk = {r[0]: r[1] for r in tsv(os.path.join(m, "dev_packages.tsv"), 2) if len(r) == 2}
added = [{"name": r[0], "version": r[1] if len(r) > 1 else ""} for r in tsv(os.path.join(m, "added_packages.tsv"), 2) if r and r[0]]
cmds, rcs = [], {}
for r in tsv(os.path.join(m, "apt_rc.tsv")):
    try: rcs[int(r[0])] = int(r[1].split("=")[1])
    except Exception: pass
for r in tsv(os.path.join(m, "apt_commands.tsv")):
    if len(r) >= 2:
        try: n = int(r[0])
        except Exception: continue
        cmds.append({"n": n, "command": r[1], "rc": rcs.get(n)})
# packages_before / after: the dpkg branch reports rows with a status column; the rpm/pacman
# branches name the installed set in base_packages.txt / packages_after_names.txt (2-R61b)
def nlines(p):
    return len([x for x in rd(p).splitlines() if x.strip()])
n_before = len([r for r in tsv(os.path.join(m, "packages_before.tsv")) if len(r) > 3 and r[3] == "install ok installed"])
n_after = len([r for r in tsv(os.path.join(m, "packages.tsv")) if len(r) > 3 and r[3] == "install ok installed"])
if not n_before:
    n_before = nlines(os.path.join(m, "base_packages.txt"))
if not n_after:
    n_after = nlines(os.path.join(m, "packages_after_names.txt")) or nlines(os.path.join(m, "packages.tsv"))
entry = {
    "protocol": "32 §4 (dev frame, 2-R61a/b)", "round": rnd, "family": fam,
    "vm": "codex-" + fam, "dev_frame_ref": "harvest/vm/devframes.json",
    "frame": frame, "dev_packages": devpk,
    "doc_packages_absent": [x for x in rd(os.path.join(m, "doc_packages_absent.txt")).strip().split(",") if x],
    "packages_before": n_before,
    "packages_after": n_after,
    "packages_added_count": len(added), "added_packages": added,
    "programs_before": len(rd(os.path.join(out, "programs_before.tsv")).splitlines()),
    "programs_after": len(rd(os.path.join(out, "programs_after.tsv")).splitlines()),
    "docs_pages_before": int((rd(os.path.join(m, "docs_before_total.txt")).strip() or "0")),
    "docs_pages_after": int((rd(os.path.join(m, "docs_after_total.txt")).strip() or "0")),
    "ssh_after": {k: v for k, v in (l.split("=", 1) for l in rd(os.path.join(m, "ssh_after.txt")).splitlines() if "=" in l)},
    "apt_commands": cmds,
    "started": rd(os.path.join(m, "devprov_started")).strip(),
    "finished": rd(os.path.join(m, "devprov_finished")).strip(),
    "recorded_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
}
os.makedirs(os.path.join(repo, "data", "vm"), exist_ok=True)
json.dump(entry, open(os.path.join(repo, "data", "vm", "devprov-%s.json" % fam), "w"), indent=1, sort_keys=True)
print("dev frame %s: packages %s -> %s (+%s), docs pages %s -> %s"
      % (fam, entry["packages_before"], entry["packages_after"], entry["packages_added_count"],
         entry["docs_pages_before"], entry["docs_pages_after"]))
PY
echo "== dev provision $FAM done"
