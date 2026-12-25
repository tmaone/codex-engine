#!/bin/sh
# 2-R50 optional availability-universe attempts: Gentoo portage tree (emerge-webrsync) and
# NixOS nixpkgs channel (nix-env -qaP). Writes only a small result file into raw/pkgs/repo/.
set -u
cd /Users/mds/codex-engine
OUTD=data/packages
L=/Users/mds/.hermes/cache/scratch/r50/universe.log
: > "$L"

# ---- gentoo
G=data/packages/gentoo-arm64-2026-12-25/raw/pkgs/repo
mkdir -p "$G"
docker rm -f pkgu-gentoo >/dev/null 2>&1
docker run -d --name pkgu-gentoo --memory 6g gentoo/stage3 sleep 1800 >/dev/null
docker exec pkgu-gentoo sh -c 'sh -c "cd /; timeout 900 emerge-webrsync > /tmp/webrsync.log 2>&1"; echo "rc=$?" >> /tmp/webrsync.log' >/dev/null 2>&1
docker cp pkgu-gentoo:/tmp/webrsync.log "$G/gentoo-webrsync.log" 2>/dev/null
docker exec pkgu-gentoo sh -c 'echo "repos:"; ls /var/db/repos; echo "ebuilds:"; find /var/db/repos/gentoo -name "*.ebuild" 2>/dev/null | wc -l; echo "cats:"; ls /var/db/repos/gentoo 2>/dev/null | wc -l' > "$G/gentoo-tree.txt" 2>&1
docker rm -f pkgu-gentoo >/dev/null 2>&1
echo "gentoo: $(cat $G/gentoo-tree.txt | tr '\n' ' ')" >> "$L"

# ---- nixos
N=data/packages/nixos-system-26.11-arm64-2026-12-25/raw/pkgs/repo
mkdir -p "$N"
docker rm -f pkgu-nixos >/dev/null 2>&1
docker run -d --name pkgu-nixos --memory 8g nixos/nix sleep 1800 >/dev/null
docker exec pkgu-nixos sh -c 'timeout 900 nix-env -qaP > /tmp/qa.txt 2> /tmp/qa.err; echo "rc=$?" > /tmp/qa.rc; wc -l < /tmp/qa.txt >> /tmp/qa.rc' >/dev/null 2>&1
docker cp pkgu-nixos:/tmp/qa.txt "$N/nix-nixpkgs-qa.txt" 2>/dev/null
docker cp pkgu-nixos:/tmp/qa.err "$N/nix-nixpkgs-qa.err" 2>/dev/null
docker cp pkgu-nixos:/tmp/qa.rc "$N/nix-nixpkgs-qa.rc" 2>/dev/null
docker rm -f pkgu-nixos >/dev/null 2>&1
echo "nixos: $(cat $N/nix-nixpkgs-qa.rc | tr '\n' ' ')" >> "$L"
echo DONE >> "$L"
