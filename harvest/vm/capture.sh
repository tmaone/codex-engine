#!/bin/sh
# harvest/vm/capture.sh <family> — capture everything inside the running VM (protocol 32 §4):
# census/programs/docs/help (harvest/in_container.sh), OS services + systemd state + /etc
# (harvest/os_services_in_container.sh), VM extras, the whole-system landscape
# (in_vm_system.sh), the uncapped subcommand pass (in-VM probe), then organize + report.
# Output snapshot: data/programs/<family>-arm64-<date>/ (SNAP_NAME overrides the date part).
set -eu
FAM=${1:?usage: capture.sh <family>}
. "$(dirname "$0")/vmlib.sh"
vm_init
vm_ensure

SNAP="$REPO/data/programs/${SNAP_NAME:-$FAM-arm64-$(date +%F)}"
PROV="$REPO/data/vm/prov/$FAM"
mkdir -p "$SNAP" "$SNAP/subcommands"
echo "== capture $FAM in $NAME -> $SNAP"

vm_sh mkdir -p "$VM_WORK"
for f in vm_common.sh in_vm_capture.sh in_vm_extra.sh in_vm_system.sh in_vm_maskboot.sh; do vm_put "$V/$f"; done
vm_put "$REPO/harvest/in_container.sh"
vm_put "$REPO/harvest/os_services_in_container.sh"
vm_put "$REPO/harvest/probe_subcommands.sh" probe.sh
if [ -f "$PROV/cfg.env" ]; then vm_put "$PROV/cfg.env"; else
  echo "-- WARN: no $PROV/cfg.env (run provision.sh first)"; fi

# ---------------------------------------------------------------- in-VM capture (root)
vm_sudo rm -rf "$VM_OUT"
vm_sudo env OUT="$VM_OUT" HARVEST_DIR="$VM_WORK" sh "$VM_WORK/in_vm_capture.sh" 2>&1 \
  | tee "$SNAP/capture.log" | tail -12

echo "-- pull $VM_OUT -> raw/"
rm -rf "$SNAP/raw_pull" "$SNAP/raw"
vm_tar_pull "$VM_OUT" "$SNAP/raw_pull"
mv "$SNAP/raw_pull/raw" "$SNAP/raw"
cp -R "$SNAP/raw_pull/meta/." "$SNAP/raw/meta/"
mv "$SNAP/raw_pull/osraw" "$SNAP/raw/osraw"
mv "$SNAP/raw_pull/sys" "$SNAP/raw/sys"
[ -f "$SNAP/raw_pull/vm-facts.tsv" ] && cp "$SNAP/raw_pull/vm-facts.tsv" "$SNAP/raw/meta/vm-facts.tsv"
rm -rf "$SNAP/raw_pull"
# the provision stage's pre-provision census: added_for_docs = programs the frame+docs brought
if [ -f "$PROV/out/programs_before.tsv" ]; then cp "$PROV/out/programs_before.tsv" "$SNAP/raw/programs_before.tsv"; fi
for f in apt.log; do [ -f "$PROV/out/$f" ] && cp "$PROV/out/$f" "$SNAP/raw/meta/provision-$f"; done
cp "$PROV/out/meta/versions.tsv" "$SNAP/raw/meta/provision-versions.tsv" 2>/dev/null || true

# ---------------------------------------------------------------- organize (phase 1) + subcommands
echo "-- organize (phase 1: needed for subcommand candidates)"
python3 "$REPO/harvest/organize.py" "$SNAP" > "$SNAP/organize.log" 2>&1 || { tail -5 "$SNAP/organize.log"; exit 1; }
python3 "$REPO/harvest/extract_subcommands.py" "$SNAP" >/dev/null
python3 "$REPO/harvest/organize_subcommands.py" --tasks "$SNAP" --depth 1
N1=$(grep -c '' "$SNAP/subcommands/tasks_depth1.tsv" 2>/dev/null || echo 0)
echo "-- subcommand pass: depth-1 tasks $N1"
vm_sh mkdir -p "$VM_OUT.sub"
vm_sudo rm -rf "$VM_OUT.sub"
vm_put "$SNAP/subcommands/tasks_depth1.tsv" tasks_depth1.tsv
vm_sudo unshare -m sh "$VM_WORK/in_vm_maskboot.sh" env OUT="$VM_OUT.sub" PAR=4 sh "$VM_WORK/probe.sh" "$VM_WORK/tasks_depth1.tsv" "$VM_OUT.sub" \
  2>&1 | tee "$SNAP/subcommands/probe_depth1.log" | tail -2
rm -rf "$SNAP/sub1"; vm_tar_pull "$VM_OUT.sub" "$SNAP/sub1"
rm -rf "$SNAP/raw/sub"; mv "$SNAP/sub1/sub" "$SNAP/raw/sub"; rm -rf "$SNAP/sub1"
python3 "$REPO/harvest/organize_subcommands.py" "$SNAP" > "$SNAP/subcommands/organize1.log" 2>&1
N2=$(grep -c '' "$SNAP/subcommands/tasks_depth2.tsv" 2>/dev/null || echo 0)
echo "-- subcommand pass: depth-2 tasks $N2"
if [ "$N2" -gt 0 ]; then
  vm_sudo rm -rf "$VM_OUT.sub"
  vm_put "$SNAP/subcommands/tasks_depth2.tsv" tasks_depth2.tsv
  vm_sudo unshare -m sh "$VM_WORK/in_vm_maskboot.sh" env OUT="$VM_OUT.sub" PAR=4 sh "$VM_WORK/probe.sh" "$VM_WORK/tasks_depth2.tsv" "$VM_OUT.sub" \
    2>&1 | tee "$SNAP/subcommands/probe_depth2.log" | tail -2
  rm -rf "$SNAP/sub2"; vm_tar_pull "$VM_OUT.sub" "$SNAP/sub2"
  cp -R "$SNAP/sub2/sub/." "$SNAP/raw/sub/"
  rm -rf "$SNAP/sub2"
  python3 "$REPO/harvest/organize_subcommands.py" "$SNAP" > "$SNAP/subcommands/organize2.log" 2>&1
fi
NAME="codex-$FAM" python3 "$REPO/harvest/subcommands_report.py" "$SNAP" > "$SNAP/raw/subcommands_report.log" 2>&1 || true
vm_sudo rm -rf "$VM_OUT.sub"

python3 "$V/vmreport.py" capture "$FAM" "$SNAP" | tee "$SNAP/capture_report.txt"
echo "== capture $FAM done -> $SNAP"
