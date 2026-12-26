#!/bin/sh
# harvest/vm/trim.sh <family> — trim + compact the VM disk (protocol 32 §6) and record sizes.
#   fstrim -av inside (discard), stop, measure the sparse disk before/after, write trim JSON.
set -eu
FAM=${1:?usage: trim.sh <family>}
. "$(dirname "$0")/vmlib.sh"
vm_init

BEFORE=$(du -sm "$LIMA_STATE" 2>/dev/null | cut -f1 || echo 0)
DISK_BEFORE=$(du -sm "$LIMA_STATE/disk" 2>/dev/null | cut -f1 || echo 0)
if [ "$(vm_status)" = "Running" ]; then
  echo "-- fstrim -av inside $NAME"
  # busybox fstrim (alpine) understands only -o/-l/-m/-v and a MOUNTPOINT, no -a: the util-linux
  # form fails with "unrecognized option: a" and nothing is discarded — fall back to `fstrim -v /`
  if vm_sudo fstrim -av >"$REPO/data/vm/trim-$FAM.fstrim.txt" 2>&1 && [ -s "$REPO/data/vm/trim-$FAM.fstrim.txt" ]; then
    cat "$REPO/data/vm/trim-$FAM.fstrim.txt"
  else
    echo "-- fstrim -av unsupported in the guest (busybox fstrim?): trying fstrim -v /"
    { echo "\$ fstrim -av"; cat "$REPO/data/vm/trim-$FAM.fstrim.txt" 2>/dev/null; echo "\$ fstrim -v /"; vm_sudo fstrim -v / 2>&1; } \
      | tee "$REPO/data/vm/trim-$FAM.fstrim.txt" || true
  fi
  DURING=$(du -sm "$LIMA_STATE" 2>/dev/null | cut -f1 || echo 0)
  echo "-- stop $NAME"
  limactl stop --tty=false "$NAME" >/dev/null
else
  echo "-- $NAME is not running; skipping fstrim"
  DURING=$BEFORE
fi
AFTER=$(du -sm "$LIMA_STATE" 2>/dev/null | cut -f1 || echo 0)
DISK_AFTER=$(du -sm "$LIMA_STATE/disk" 2>/dev/null | cut -f1 || echo 0)
APARENT=$(python3 -c 'import os,sys; print(os.path.getsize(sys.argv[1]) >> 20)' "$LIMA_STATE/disk" 2>/dev/null || echo 0)
python3 - "$FAM" "$BEFORE" "$DURING" "$AFTER" "$DISK_BEFORE" "$DISK_AFTER" "$APARENT" "$REPO" <<'PY'
import json, os, sys, time
fam, before, during, after, db, da, ap, repo = sys.argv[1], *(int(x) for x in sys.argv[2:8]), sys.argv[8]
entry = {"protocol": "32 §6 (trim)", "round": "2-R52", "family": fam, "vm": "codex-" + fam,
         "at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
         "instance_dir_mib": {"before": before, "after_fstrim_running": during, "after_stop": after,
                              "reclaimed": before - after},
         "disk_file_mib": {"allocated_before": db, "allocated_after": da, "apparent": ap,
                           "reclaimed": db - da},
         "fstrim_log": "data/vm/trim-%s.fstrim.txt" % fam,
         "vm_state": "stopped (left present for iteration)"}
os.makedirs(os.path.join(repo, "data", "vm"), exist_ok=True)
p = os.path.join(repo, "data", "vm", "trim-%s.json" % fam)
if os.path.isfile(p):
    try:
        prev = json.load(open(p))
        entry["passes"] = (prev.get("passes") or ([{"at": prev.get("at"), "instance_dir_mib": prev.get("instance_dir_mib")}])) + \
                          [{"at": entry["at"], "instance_dir_mib": entry["instance_dir_mib"]}]
    except Exception:
        pass
json.dump(entry, open(p, "w"), indent=1, sort_keys=True)
rp = os.path.join(repo, "docs", "2-research", "data", "program-surface", "VM-trim.json")
d = json.load(open(rp)) if os.path.isfile(rp) else {"protocol": "32 §6", "round": "2-R52", "families": {}}
d["families"][fam] = entry
json.dump(d, open(rp, "w"), indent=1, sort_keys=True)
print("trim: instance %d -> %d MiB (reclaimed %d), disk file %d -> %d MiB (apparent %d)"
      % (before, after, before - after, db, da, ap))
PY
