#!/bin/sh
# harvest/vm/capture_dev.sh <canonical> — capture the DEVELOPMENT landscape inside the running
# codex-* VM (2-R61a) AFTER provision_dev.sh installed the dev frame.
# Same snapshot layout as the 2-R48 container dev snapshot:
#   data/development/<canonical>-arm64-<date>/  (default 2026-12-26; SNAP_NAME overrides)
#     programs/ os/man os/{info,completions,docs,man-index,descriptions,package-db,licences}
#     programs.jsonl subcommands/ raw/ devlog/ _snapshot.json _image.txt
# Covers the dev programs + all help forms + subcommands (depth 1/2, git --list-cmds seed) +
# completions + dev docs. The as-shipped/dev-frame split comes from data/vm/devprov/<canonical>
# (programs_before.tsv = pre-dev census, docs_before.tsv, dev_packages.tsv, dev_frame.txt).
set -eu
FAM=${1:?usage: capture_dev.sh <canonical>}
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

DEFAULTS="$(python3 - "$FAM" "$V/pins.json" <<'PY'
import json, sys
fam, pf = sys.argv[1], sys.argv[2]
p = json.load(open(pf))["pins"][fam]
print(p.get("owner") or "none")
PY
)"
OWNER=${OWNER:-$DEFAULTS}
SHORT=$(echo "$FAM" | sed 's/-[0-9].*$//')
SNAP="$REPO/data/development/${SNAP_NAME:-$FAM-arm64-$(date +%F)}"
DEVP="$REPO/data/vm/devprov/$FAM"
[ -f "$DEVP/out/meta/devprov_finished" ] || { echo "no dev provision in $DEVP — run provision_dev.sh $FAM first" >&2; exit 2; }
mkdir -p "$SNAP" "$SNAP/subcommands" "$SNAP/devlog"
LOG="$SNAP/devlog"
echo "== capture dev $FAM in $NAME -> $SNAP"

# cfg.env (in_container.sh contract: FAM short, OWNER, DOCS_EXCLUDE irrelevant here)
python3 - "$FAM" "$SHORT" "$OWNER" >"$LOG/cfg.env" <<'PY'
import sys
fam, short, owner = sys.argv[1], sys.argv[2], sys.argv[3]
print("FAM=%s" % short); print("OWNER=%s" % owner); print("DOCS_EXCLUDE=")
PY

vm_sh mkdir -p "$VM_WORK"
for f in vm_common.sh in_vm_maskboot.sh; do vm_put "$V/$f"; done
vm_put "$REPO/harvest/in_container.sh"
vm_put "$REPO/harvest/probe_subcommands.sh" probe.sh
vm_put "$LOG/cfg.env"
# in_container.sh prep hook: the dev frame is already installed (prep_dev); no prep.sh is pushed,
# so the sweep only re-censuses and harvests.

# ---------------------------------------------------------------- in-VM program-surface sweep (root)
vm_sudo rm -rf "$VM_OUT.dev"
if vm_sudo sh -c 'command -v unshare >/dev/null 2>&1 && unshare -m true 2>/dev/null'; then
  vm_sudo unshare -m sh "$VM_WORK/in_vm_maskboot.sh" env OUT="$VM_OUT.dev" FAM="$SHORT" OWNER="$OWNER" \
    HARVEST_DIR="$VM_WORK" HELP_PAR="${HELP_PAR:-6}" sh "$VM_WORK/in_container.sh" 2>&1 | tee "$LOG/harvest-driver.log" | tail -5
else
  echo "-- WARN: unshare unavailable — running the sweep without the /boot mask"
  vm_sudo env OUT="$VM_OUT.dev" FAM="$SHORT" OWNER="$OWNER" HARVEST_DIR="$VM_WORK" \
    HELP_PAR="${HELP_PAR:-6}" sh "$VM_WORK/in_container.sh" 2>&1 | tee "$LOG/harvest-driver.log" | tail -5
fi

echo "-- pull $VM_OUT.dev -> raw/"
rm -rf "$SNAP/raw_pull" "$SNAP/raw"
vm_tar_pull "$VM_OUT.dev" "$SNAP/raw_pull"
mv "$SNAP/raw_pull/raw" "$SNAP/raw"
rm -rf "$SNAP/raw_pull"
vm_sudo rm -rf "$VM_OUT.dev"
[ -f "$SNAP/raw/harvest.log" ] && cp "$SNAP/raw/harvest.log" "$LOG/harvest.log"

# as-shipped vs added: dev-frame meta + the pre-dev census (programs_before.tsv)
for f in dev_frame.txt dev_packages.tsv docs_before.tsv docs_before_total.txt added_packages.tsv \
         packages_before.tsv packages.tsv descriptions.tsv doc_packages_absent.txt; do
  [ -f "$DEVP/out/meta/$f" ] && cp "$DEVP/out/meta/$f" "$SNAP/raw/meta/$f"
done
cp "$DEVP/out/programs_before.tsv" "$SNAP/raw/programs_before.tsv"
[ -f "$SNAP/raw/meta/programs_before.tsv" ] && cp "$DEVP/out/programs_before.tsv" "$SNAP/raw/meta/programs_before.tsv"
for f in devprov.log; do [ -f "$DEVP/$f" ] && cp "$DEVP/$f" "$LOG/$f"; done
[ -f "$DEVP/out/meta/apt_commands.tsv" ] && cp "$DEVP/out/meta/apt_commands.tsv" "$LOG/apt_commands.tsv"
[ -f "$DEVP/out/meta/apt_rc.tsv" ] && cp "$DEVP/out/meta/apt_rc.tsv" "$LOG/apt_rc.tsv"
cp "$DEVP/out/meta/dev_frame.txt" "$SNAP/raw/meta/dev_frame.txt"
[ -f "$REPO/data/vm/devprov-$FAM.json" ] && cp "$REPO/data/vm/devprov-$FAM.json" "$LOG/devprov.json"

# ---------------------------------------------------------------- organize (phase 1) + dev frame
echo "-- organize (phase 1)"
python3 "$REPO/harvest/organize.py" "$SNAP" > "$LOG/organize.log" 2>&1 || { tail -5 "$LOG/organize.log"; exit 1; }
python3 "$REPO/harvest/organize_dev.py" "$SNAP" > "$LOG/organize_dev.log" 2>&1 || { tail -5 "$LOG/organize_dev.log"; exit 1; }

# ---------------------------------------------------------------- subcommands (depth 1/2, git seed)
python3 "$REPO/harvest/extract_subcommands.py" "$SNAP" > "$LOG/extract.log" 2>&1 || echo "extract rc=$?"
if vm_sh sh -c 'command -v git >/dev/null 2>&1'; then
  vm_sh git --list-cmds=builtins,main,others 2>/dev/null | tr -d '\r' | sort -u > "$LOG/git_list_cmds.txt" || true
  python3 "$REPO/harvest/dev_git_seed.py" "$SNAP" "$LOG/git_list_cmds.txt" > "$LOG/git_seed.log" 2>&1 || true
  echo "git --list-cmds: $(grep -c '' "$LOG/git_list_cmds.txt") candidates"
fi
python3 "$REPO/harvest/organize_subcommands.py" --tasks "$SNAP" --depth 1 > "$LOG/tasks1.log" 2>&1 || echo "tasks1 rc=$?"
N1=$(grep -c '' "$SNAP/subcommands/tasks_depth1.tsv" 2>/dev/null || echo 0)
echo "-- subcommand pass: depth-1 tasks $N1"
vm_sh mkdir -p "$VM_OUT.sub"
vm_sudo rm -rf "$VM_OUT.sub"
vm_put "$SNAP/subcommands/tasks_depth1.tsv" tasks_depth1.tsv
vm_sudo unshare -m sh "$VM_WORK/in_vm_maskboot.sh" env OUT="$VM_OUT.sub" PAR=4 sh "$VM_WORK/probe.sh" "$VM_WORK/tasks_depth1.tsv" "$VM_OUT.sub" \
  2>&1 | tee "$LOG/probe_depth1.log" | tail -2
rm -rf "$SNAP/sub1"; vm_tar_pull "$VM_OUT.sub" "$SNAP/sub1"
rm -rf "$SNAP/raw/sub"; mv "$SNAP/sub1/sub" "$SNAP/raw/sub"; rm -rf "$SNAP/sub1"
python3 "$REPO/harvest/organize_subcommands.py" "$SNAP" > "$LOG/organize1.log" 2>&1 || echo "org1 rc=$?"
N2=$(grep -c '' "$SNAP/subcommands/tasks_depth2.tsv" 2>/dev/null || echo 0)
echo "-- subcommand pass: depth-2 tasks $N2"
if [ "${N2:-0}" -gt 0 ]; then
  vm_sudo rm -rf "$VM_OUT.sub"
  vm_put "$SNAP/subcommands/tasks_depth2.tsv" tasks_depth2.tsv
  vm_sudo unshare -m sh "$VM_WORK/in_vm_maskboot.sh" env OUT="$VM_OUT.sub" PAR=4 sh "$VM_WORK/probe.sh" "$VM_WORK/tasks_depth2.tsv" "$VM_OUT.sub" \
    2>&1 | tee "$LOG/probe_depth2.log" | tail -2
  rm -rf "$SNAP/sub2"; vm_tar_pull "$VM_OUT.sub" "$SNAP/sub2"
  cp -R "$SNAP/sub2/sub/." "$SNAP/raw/sub/"
  rm -rf "$SNAP/sub2"
  python3 "$REPO/harvest/organize_subcommands.py" "$SNAP" > "$LOG/organize2.log" 2>&1 || echo "org2 rc=$?"
fi
vm_sudo rm -rf "$VM_OUT.sub"
NAME="codex-$FAM" python3 "$REPO/harvest/subcommands_report.py" "$SNAP" > "$LOG/report.log" 2>&1 || true
# re-annotate the dev frame after the subcommand pass (keeps counts/flags in _snapshot.json)
python3 "$REPO/harvest/organize_dev.py" "$SNAP" > "$LOG/organize_dev.log" 2>&1 || true
echo "== capture dev $FAM done -> $SNAP"
