#!/bin/sh
# harvest/vm/organize.sh <family> [snapshot-dir] — build the VM snapshot layout (protocol 32 §4):
#   programs/            (harvest/organize.py: programs.jsonl, meta.json, man, help, docs, sub)
#   os/man os/info ...   (the unattached corpora, same as the container snapshot)
#   os/services/         (units/, enum/, knobs/, cron/, meta/, services.jsonl)  ← 2-R49 layer, real state
#   os/etc/              (etc-tree.tsv, etc-dirs.txt, files/)
#   os/system/           (state/, kernel/, devices/, network/, logging/, pam/, time/, packages/,
#                         etc-extra/)  ← the whole-system landscape a container cannot give
#   _snapshot.json       (source: vm, pin, capture_date, frame alignment, counts)
#   manifest.json        (bytes + sha256 of every curated file)
set -eu
FAM=${1:?usage: organize.sh <family> [snapshot-dir]}
REPO=$(cd "$(dirname "$0")/../.." && pwd)
V="$REPO/harvest/vm"
if [ -n "${2:-}" ]; then SNAP=$2; else
  SNAP=$(ls -d "$REPO/data/programs/$FAM"-arm64-* 2>/dev/null | tail -1)
fi
[ -d "$SNAP/raw" ] || { echo "no raw capture in $SNAP — run capture.sh $FAM first" >&2; exit 2; }
echo "== organize $FAM -> $SNAP"

python3 "$REPO/harvest/organize.py" "$SNAP" > "$SNAP/organize.log" 2>&1

if [ -d "$SNAP/raw/sub" ]; then
  python3 "$REPO/harvest/organize_subcommands.py" "$SNAP" > "$SNAP/subcommands/organize_final.log" 2>&1
  NAME="codex-$FAM" python3 "$REPO/harvest/subcommands_report.py" "$SNAP" > "$SNAP/raw/subcommands_report.log" 2>&1 || true
fi

# ---- OS services / system configuration layer (real systemd state from the booted VM)
if [ -d "$SNAP/raw/osraw" ]; then
  STAGE="$SNAP/raw/_os_stage"
  rm -rf "$STAGE"; mkdir -p "$STAGE"
  ln -s ../osraw "$STAGE/raw"
  python3 "$REPO/harvest/organize_services.py" "$STAGE" > "$SNAP/os_services_organize.log" 2>&1
  mkdir -p "$SNAP/os/services" "$SNAP/os/etc"
  rm -rf "$SNAP/os/services/units" "$SNAP/os/services/enum" "$SNAP/os/services/knobs" \
         "$SNAP/os/services/cron" "$SNAP/os/services/meta" "$SNAP/os/etc"
  for d in units enum knobs cron meta services.jsonl _snapshot.json; do
    [ -e "$STAGE/$d" ] && mv "$STAGE/$d" "$SNAP/os/services/"
  done
  if [ -d "$STAGE/etc" ]; then cp -R "$STAGE/etc/." "$SNAP/os/etc/"; fi
  rm -rf "$STAGE"
fi

# ---- whole-system landscape (state, kernel, devices, network, logging, pam, time, packages)
if [ -d "$SNAP/raw/sys" ]; then
  rm -rf "$SNAP/os/system"
  mkdir -p "$SNAP/os/system"
  cp -R "$SNAP/raw/sys/." "$SNAP/os/system/"
  if [ -f "$SNAP/os/system/etc-extra/etc-extra.tar" ]; then
    mkdir -p "$SNAP/os/system/etc-extra/root"
    tar -C "$SNAP/os/system/etc-extra/root" -xf "$SNAP/os/system/etc-extra/etc-extra.tar" 2>/dev/null || true
  fi
  mkdir -p "$SNAP/os/system/meta"
  for f in "$SNAP/raw/meta"/vm-* "$SNAP/raw/meta/vm-facts.tsv"; do [ -f "$f" ] && cp "$f" "$SNAP/os/system/meta/"; done
fi

# credential material never stays in a snapshot (guest SSH host keys, machine-id, *.key)
python3 "$V/vmsanitize.py" "$SNAP"

python3 "$V/vmreport.py" finalize "$FAM" "$SNAP"
python3 "$V/vmreport.py" manifest "$FAM" "$SNAP"
python3 "$V/vmreport.py" capture "$FAM" "$SNAP"
echo "== organize $FAM done"
