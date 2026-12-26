#!/bin/sh
# harvest/vm/provision.sh <family> — cloud-init provisioning of the pinned VM (protocol 32 §4).
# Pushes harvest/vm/{vm_common.sh,in_vm_provision.sh,cfg.env,frame_packages.txt,doc_packages.txt}
# to the guest, runs the in-VM provisioner as root (logged apt commands), pulls the result
# back to data/vm/prov/<family>/ and writes data/vm/provision-<family>.json (+ VM-provision.json).
set -eu
FAM=${1:?usage: provision.sh <family>}
. "$(dirname "$0")/vmlib.sh"
vm_init
vm_ensure

STAGE="$REPO/data/vm/prov/$FAM"
mkdir -p "$STAGE"
python3 - "$FAM" "$V/pins.json" >"$STAGE/cfg.env" <<'PY'
import json, sys
fam = sys.argv[1]
pins = json.load(open(sys.argv[2]))["pins"][fam]
print("FAM=%s" % fam)
print("OWNER=%s" % (pins.get("owner") or "none"))
print("DOCS_EXCLUDE=%s" % (pins.get("docs_suppression_file") or ""))
PY
python3 - "$FAM" "$V/pins.json" >"$STAGE/frame_packages.txt" <<'PY'
import json, sys
p = json.load(open(sys.argv[2]))["pins"][sys.argv[1]]
print(" ".join(p.get("frame_packages") or []))
PY
python3 - "$FAM" "$V/pins.json" >"$STAGE/doc_packages.txt" <<'PY'
import json, sys
p = json.load(open(sys.argv[2]))["pins"][sys.argv[1]]
print(" ".join(p.get("doc_packages") or []))
PY

vm_sh mkdir -p "$VM_WORK"
for f in vm_common.sh in_vm_provision.sh; do vm_put "$V/$f"; done
for f in cfg.env frame_packages.txt doc_packages.txt; do vm_put "$STAGE/$f"; done

echo "== provision $FAM in $NAME (log: data/vm/prov/$FAM/apt.log)"
vm_sudo rm -rf "$VM_OUT.prov"
vm_sudo env OUT="$VM_OUT.prov" sh "$VM_WORK/in_vm_provision.sh" 2>&1 | tee "$STAGE/provision.log" | tail -20
rm -rf "$STAGE/out"
vm_tar_pull "$VM_OUT.prov" "$STAGE/out"

# ---- frame alignment (owner rule, 2-R52): match the VM package set to the default-release frame
echo "-- frame alignment vs the container frame (data/programs/<container-snapshot>/os/package-db)"
python3 "$V/vmframe.py" align "$FAM" "$STAGE/out/meta/packages.tsv" "$STAGE" >"$STAGE/align-before.json"
python3 - "$STAGE/align-before.json" <<'PY'
import json, sys
d = json.load(open(sys.argv[1]))
print("   target %s (%d pkgs) vs VM (%d pkgs): missing %d, extra %d -> %s"
      % (d.get("target_snapshot"), d.get("target_installed", 0), d.get("vm_installed", 0),
         d.get("missing_count", 0), d.get("extra_vm_only_count", 0), d.get("verdict")))
PY
MISSING=$(python3 -c 'import json,sys;d=json.load(open(sys.argv[1]));print(d.get("missing_count",0))' "$STAGE/align-before.json")
if [ "$MISSING" != "0" ]; then
  echo "-- installing $MISSING missing frame packages in the VM"
  vm_put "$STAGE/align_packages.txt"
  vm_put "$V/in_vm_align.sh"
  vm_sudo env OUT="$VM_OUT.prov" HARVEST_DIR="$VM_WORK" sh "$VM_WORK/in_vm_align.sh" 2>&1 | tee -a "$STAGE/provision.log" | tail -5
  rm -rf "$STAGE/out"
  vm_tar_pull "$VM_OUT.prov" "$STAGE/out"
  python3 "$V/vmframe.py" align "$FAM" "$STAGE/out/meta/packages.tsv" "$STAGE" >"$STAGE/align-after.json"
else
  cp "$STAGE/align-before.json" "$STAGE/align-after.json"
fi
python3 "$V/vmreport.py" provision "$FAM" "$STAGE/out" | tee "$STAGE/report.txt"

# optional post-provision boot check (PROV_REBOOT=1): the provisioned guest must still boot
# (2-R53 fedora-45: a kernel-core reinstall deleted /boot/initramfs-*.img and the VM never
# came back after the first stop; this check catches that class of breakage in the stage that
# caused it, not on the next family's reboot)
if [ "${PROV_REBOOT:-0}" = 1 ]; then
  echo "-- post-provision reboot check"
  limactl stop --tty=false "$NAME" >/dev/null
  limactl start --tty=false "$NAME" >/dev/null 2>&1
  # systemd distros: is-system-running; OpenRC (alpine): the runlevel view (`rc-status --all`),
  # NOT `rc-status --crashed` (which lists chronyd/syslog/acpid on this image although --all
  # shows them started).  Poll up to ~30 s for the boot to settle.
  vm_sh sh -c 'if command -v systemctl >/dev/null 2>&1; then s=$(systemctl is-system-running 2>&1); else i=0; while [ $i -lt 15 ]; do c=$(rc-status --all 2>/dev/null | grep -c crashed); [ "$c" = 0 ] && break; i=$((i+1)); sleep 2; done; if [ "$c" = 0 ]; then s="running (openrc)"; else s="degraded (openrc: $c crashed)"; fi; fi; echo "post-provision boot: state=$s kernel=$(uname -r)"' \
    | tee -a "$STAGE/report.txt"
fi
