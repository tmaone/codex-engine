#!/bin/sh
# 2-R50 capture run for the remaining families (sequential; one container at a time)
set -u
cd /Users/mds/codex-engine
run() { echo "---- $1"; sh harvest/run_packages_family.sh "$2" "$3" "data/packages/$4-arm64-2026-12-25" ${5:-}; }
run debian   debian   debian:13                debian-13
run fedora   fedora   fedora:45                fedora-45
run opensuse opensuse opensuse/tumbleweed      opensuse-tumbleweed
run arch     arch     menci/archlinuxarm       arch
run gentoo   gentoo   gentoo/stage3            gentoo
run nixos    nixos    nixos/nix                nixos-system-26.11 "--memory 8g"
run alpine   alpine   alpine:3.24              alpine-3.24
echo ALLDONE
