#!/usr/bin/env python3
"""harvest/vm/vmpin.py — image pin for the VM snapshot pipeline (protocol 32 §2).

One pin per family in harvest/vm/pins.json: distro release, image URL, **sha256**, release
date, arch aarch64, the Lima template it was resolved from, and the expected version
identifiers (/etc/os-release VERSION_ID).  The image file is cached under data/vm/images/
(git-ignored) and checksum-verified on every create.

usage:
  vmpin.py pin <family> [--update] [--no-download]   resolve + download + verify + record
  vmpin.py show [<family>]                            print the pin(s)
  vmpin.py path <family>                              print the cached image path
  vmpin.py verify <family>                            re-verify the cached image sha256

Pin rules (protocol 32 §2):
  * "latest at pin time, pinned once": the resolver prefers the newest **pinned release**
    entry of the Lima image list (location carries `release-YYYYMMDD` and a digest) for the
    host arch; when the template carries only an unpinned `release/` URL (no digest), that
    URL is resolved once (redirect → the dated release), downloaded and hashed, and the
    resulting URL+sha256 are frozen into pins.json.
  * `--update` re-resolves the unpinned latest URL, downloads, hashes and records the
    change (old pin kept in `history`) — a pin bump is a deliberate, recorded event.
"""
from __future__ import annotations

import argparse
import datetime as dt
import hashlib
import json
import os
import re
import shutil
import sys
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
PINS = os.path.join(HERE, "pins.json")
IMAGES = os.path.join(REPO, "data", "vm", "images")
DATA_VM = os.path.join(REPO, "data", "vm")
REPORT_DIR = os.path.join(REPO, "docs", "2-research", "data", "program-surface")
TEMPLATES = os.environ.get("LIMA_TEMPLATES", "/opt/homebrew/share/lima/templates")

try:
    import yaml
except Exception:  # pragma: no cover
    yaml = None

ARCH = "aarch64"
RELEASE_RE = re.compile(r"release-(\d{4})(\d{2})(\d{2})")
# Debian cloud images date their releases in the path, not with a `release-` prefix:
#   https://cloud.debian.org/images/cloud/trixie/20261217-2695/debian-13-genericcloud-arm64-20261217-2695.qcow2
DATED_RE = re.compile(r"(?:^|/)(\d{4})(\d{2})(\d{2})-(\d+)/")


def release_of(url):
    """(release, release_date) of a dated image URL; ("rolling", None) when undated."""
    m = RELEASE_RE.search(url)
    if m:
        return "release-" + "".join(m.groups()), "%s-%s-%s" % m.groups()
    m = DATED_RE.search(url)
    if m:
        return "%s%s%s-%s" % m.groups(), "%s-%s-%s" % m.groups()[:3]
    return "rolling", None

# Per-family expected identifiers + frame plan.  Only the pilot (ubuntu-26.04) is exercised;
# the rest are parameterised for the following migration tasks (protocol 32 §8).
FAMILIES = {
    "ubuntu-26.04": {
        "distro": "ubuntu", "version": "26.04", "codename": "resolute", "owner": "dpkg",
        "template": "ubuntu-26.04.yaml", "expected_version_id": "26.04",
        "container_snapshot": "ubuntu-26.04-arm64-2026-12-23",
        "frame_packages": ["ubuntu-standard", "man-db", "manpages", "info",
                           "bash-completion", "groff"],
        "doc_packages": ["manpages", "manpages-dev", "manpages-posix", "manpages-posix-dev"],
        "doc_package_versions_expected": {"manpages": "6.17", "manpages-dev": "6.17",
                                          "manpages-posix": "2017a", "manpages-posix-dev": "2017a"},
        "docs_suppression_file": "/etc/dpkg/dpkg.cfg.d/excludes",
    },
    "debian-13": {
        "distro": "debian", "version": "13", "codename": "trixie", "owner": "dpkg",
        "template": "debian-13.yaml", "expected_version_id": "13",
        "container_snapshot": "debian-13-arm64-2026-12-23",
        # container frame (harvest/prep-debian.sh): man-db manpages info bash-completion groff
        # + the tasksel `standard` task (the Debian analogue of ubuntu-standard)
        "frame_packages": ["man-db", "manpages", "info", "bash-completion", "groff", "@standard"],
        # manpages-posix / manpages-posix-dev were dropped from trixie; manpages-dev restores
        # man2/man3 (2-R45: container fetched manpages-dev 6.9.1)
        "doc_packages": ["manpages", "manpages-dev"],
        "doc_package_versions_expected": {"manpages": "6.9.1", "manpages-dev": "6.9.1"},
        "docs_suppression_file": "/etc/dpkg/dpkg.cfg.d/excludes",
    },
    "fedora-45": {
        "distro": "fedora", "version": "45", "owner": "rpm",
        "template": "fedora-45.yaml", "expected_version_id": "45",
        "container_snapshot": "fedora-45-arm64-2026-12-23",
        "frame_packages": ["@standard"], "doc_packages": ["man-pages", "man-db", "info", "bash-completion"],
        "doc_package_versions_expected": {"man-pages": "6.13", "man-db": "2.13.1", "info": "7.3",
                                          "bash-completion": "2.18"},
        "docs_suppression_file": "/etc/dnf/dnf.conf",
    },
    "alpine-3.24": {
        "distro": "alpine", "version": "3.24", "owner": "apk",
        "template": "alpine-3.24.yaml", "expected_version_id": "3.24",
        # container-extension snapshot (data/container-extension/, not data/programs/): the
        # alpine minirootfs 3.24.4 frame = 18 packages, plus prep-alpine.sh's man-pages + mandoc
        # (2-R45 docs) and the 2-R49 openrc supplemental install (apk add openrc)
        "container_snapshot": "alpine-3.24-arm64-2026-12-23",
        "container_snapshot_root": "container-extension",
        "frame_packages": ["man-pages", "mandoc", "openrc"],
        "doc_packages": ["man-pages", "mandoc"],
        "doc_package_versions_expected": {"man-pages": "6.18", "mandoc": "1.14.6"},
        # alpine-cloudimages ships docs (no doc-strip option in apk); nothing to override
        "docs_suppression_file": None,
    },
    # 2-R60: the family key IS the canonical id (arch-arm64-<date>, data/system/arch, data/docs/arch)
    "arch": {
        "distro": "arch", "version": "rolling", "owner": "pacman",
        "template": "archlinux.yaml", "expected_version_id": None,
        "container_snapshot": "arch-arm64-2026-12-23",
        # container frame (harvest/prep-arch.sh): pacman -Syu man-db man-pages bash-completion
        # on the menci/archlinuxarm base (Arch Linux ARM, ID=archarm)
        "frame_packages": ["man-db", "man-pages", "bash-completion"],
        "doc_packages": ["man-pages", "man-db"],
        "doc_package_versions_expected": {"man-db": "2.13.3", "man-pages": "6.20",
                                          "bash-completion": "2.19.0"},
        # the Lima archlinux.yaml aarch64 entry is the community arch-boxes-arm v20220323 build:
        # it ships no EFI loader (u-boot layout /Image + /dtbs, no /EFI/BOOT/BOOTAA64.EFI) and
        # neither vz nor qemu-EFI can boot it (2-R55).  The image is therefore built from the
        # official Arch Linux ARM aarch64 rootfs tarball by harvest/vm/arch_img_build.sh.
        "local_image": {
            "image_file": "Arch-Linux-aarch64-cloudimg-2026-12-26.qcow2",
            "resolved_by": "built-from-official-tarball",
            "release": "rolling", "release_date": "2026-12-26",
            "source_tarball_url": "http://os.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz",
            "source_tarball_mirror": "http://va.us.mirror.archlinuxarm.org/os/ArchLinuxARM-aarch64-latest.tar.gz",
            "source_tarball_file": "ArchLinuxARM-aarch64-latest.tar.gz",
            "source_tarball_sha256": "42a4eeaa038994ffd31fa173256ef2f0ef511358eeb41b9ea1f8626391b9b319",
            "source_tarball_bytes": 829367415,
            "source_tarball_date": "2026-12-26",
            "builder": "harvest/vm/arch_img_build.sh",
            "layout": "GPT: 512 MiB FAT32 ESP (systemd-boot EFI/BOOT/BOOTAA64.EFI, /Image, /initramfs-linux.img, loader entries) + 7 GiB ext4 root; cloud-init (NoCloud), openssh, systemd-networkd DHCP, cloud-utils/growpart",
            "provenance": "official Arch Linux ARM aarch64 rootfs tarball (archlinuxarm.org) -> cloud image; mirrors: core/extra/alarm/aur from mirror.archlinuxarm.org",
            "rejected": "Lima archlinux.yaml aarch64 image (github.com/mcginty/arch-boxes-arm v20220323, sha256 2495262e…): no EFI loader, unbootable under vz/qemu-EFI",
        },
    },
    "opensuse-tumbleweed": {
        "distro": "opensuse", "version": "rolling", "owner": "rpm",
        "template": "experimental/opensuse-tumbleweed.yaml", "expected_version_id": None,
        "container_snapshot": "opensuse-tumbleweed-arm64-2026-12-23",
        # container frame (harvest/prep-opensuse.sh): gawk + man man-pages bash-completion info
        # + the base/enhanced_base patterns (zypper -t pattern base enhanced_base)
        "frame_packages": ["man", "man-pages", "info", "bash-completion", "gawk",
                           "patterns-base-base", "patterns-base-enhanced_base"],
        # man-pages-posix 2017a is the 2-R45 fetch (man0p/man1p/man3p): installed natively here
        "doc_packages": ["man-pages-posix"],
        "doc_package_versions_expected": {"man": "2.13.3", "man-pages": "6.20",
                                          "man-pages-posix": "2017a", "bash-completion": "2.19.0",
                                          "info": "7.3"},
        # the Tumbleweed image ships /usr/etc/zypp/zypp.conf.d/50-excludedocs.conf
        # (rpm.install.excludedocs = yes) — docs are stripped unless overridden
        "docs_suppression_file": "/usr/etc/zypp/zypp.conf.d/50-excludedocs.conf",
    },
    "gentoo": {
        "distro": "gentoo", "version": "rolling", "owner": "emerge",
        "template": "experimental/gentoo.yaml", "expected_version_id": None,
        "container_snapshot": "gentoo-arm64-2026-12-23",
        # container frame (harvest/prep-gentoo.sh): the official gentoo/stage3 openrc image
        # already ships man-db / man-pages / texinfo; prep adds bash-completion + gentoolkit
        "frame_packages": ["app-shells/bash-completion", "app-portage/gentoolkit",
                           "sys-apps/man-db", "sys-apps/man-pages", "sys-apps/texinfo"],
        "doc_packages": ["sys-apps/man-pages-posix"],
        # the official arm64 binhost carries man-pages-posix 2013a (2-R45's 2017a was the Fedora
        # rpm fetch; sys-apps/man-pages 6.17-r1 is what the container frame holds)
        "doc_package_versions_expected": {"man-pages": "6.17", "man-db": "2.13.3",
                                          "texinfo": "7.3", "man-pages-posix": "2013a"},
        # emerge has no doc-stripping switch; the stage3 ships its docs (man-db + man-pages)
        "docs_suppression_file": None,
        # the Lima experimental/gentoo.yaml template has ONE image, x86_64 only (qemu, amd64
        # openstack) — no aarch64 entry.  Gentoo releng's only aarch64 disk image
        # (releases/arm64/autobuilds/20261220T234601Z/di-arm64-cloudinit-20261220T234601Z.qcow2,
        # sha256 f0f7263f…, 1.19 GB) is built from the systemd profile (make.profile ->
        # .../23.0/systemd, sys-apps/systemd-261.2) and carries no OpenRC init; the container
        # snapshot is the official stage3 OpenRC image.  The image is therefore built from the
        # official stage3-arm64-openrc tarball by harvest/vm/gentoo_img_build.sh (the Arch
        # precedent, 2-R55): OpenRC + GRUB arm64-efi + gentoo-kernel-bin + cloud-init NoCloud.
        "local_image": {
            "image_file": "gentoo-openrc-arm64-cloudimg-2026-12-26.qcow2",
            "resolved_by": "built-from-official-stage3",
            "release": "rolling", "release_date": "2026-12-26",
            "source_tarball_url": "https://distfiles.gentoo.org/releases/arm64/autobuilds/20261220T234601Z/stage3-arm64-openrc-20261220T234601Z.tar.xz",
            "source_tarball_mirror": "https://gentoo.osuosl.org/releases/arm64/autobuilds/20261220T234601Z/stage3-arm64-openrc-20261220T234601Z.tar.xz",
            "source_tarball_file": "stage3-arm64-openrc-20261220T234601Z.tar.xz",
            "source_tarball_sha256": "78769068434c7378f0628b1b5e054ac3d57022107358073853b68c37de6341cb",
            "source_tarball_bytes": 247971820,
            "source_tarball_date": "2026-12-20",
            "builder": "harvest/vm/gentoo_img_build.sh",
            "layout": "GPT: 512 MiB FAT32 ESP (releng GRUB arm64-efi removable EFI/BOOT/BOOTAA64.EFI + /boot/grub/arm64-efi, /boot/kernel-6.18.68-gentoo-dist + initramfs-6.18.68-gentoo-dist.img, manual grub.cfg with net.ifnames=0) + 7 GiB ext4 root taken from the official di-arm64-cloudinit image (kernel, initramfs, GRUB and /usr/lib/modules/6.18.68-gentoo-dist are the releng systemd-profile artefacts — the arm64 binhost has no sys-kernel/gentoo-kernel-bin); OpenRC (PID 1 sysvinit -> openrc, udev-init-scripts), sshd + dhcpcd in the default runlevel (netifrc config_eth0=dhcp), virtio_pci/virtio_mmio/virtio_net in /etc/conf.d/modules (udev coldplug did not load virtio_net under VZ), sudo 1.9.17_p2 + growpart 0.0.32-r1 + libselinux/libsepol (--nodeps binpkgs: a full resolution of sudo pulls virtual/mta->nullmailer->virtual/logger->systemd), Lima user mds (uid 1000, wheel/users, NOPASSWD sudo) + the host's Lima public key baked in /home/mds/.ssh/authorized_keys (cloud-init is ~arm64 and absent from the binhost: no cloud-init on this image), no ssh host keys / empty machine-id",
            "provenance": "official Gentoo stage3-arm64-openrc tarball (distfiles.gentoo.org/releases/arm64/autobuilds/20261220T234601Z) + official arm64 binhost (distfiles.gentoo.org/releases/arm64/binpackages/23.0/arm64, openrc 23.0 profile)",
            "rejected": "Lima experimental/gentoo.yaml has no aarch64 image (one x86_64 qemu/amd64 openstack image: gentoo-openstack-amd64-default-latest.qcow2, no digest, vmType qemu); the only official aarch64 cloud image (di-arm64-cloudinit-20261220T234601Z.qcow2, sha256 f0f7263f18b4c0bb7021e46aa1e124658f3730c9171d6ae7217ed4e4c6e42451) is systemd-profile (make.profile -> 23.0/systemd, sys-apps/systemd-261.2)",
        },
    },
    # 2-R60: canonical id nixos-26.11 (nixos-26.11-arm64-<date>, data/system/nixos-26.11, data/docs/nixos)
    "nixos-26.11": {
        "distro": "nixos", "version": "26.11", "owner": "nix",
        # no Lima template exists for NixOS (/opt/homebrew/share/lima/templates has none) —
        # the image is built (below), the generated YAML carries no `base:` template
        "template": None, "expected_version_id": "26.11",
        "container_snapshot": "nixos-system-26.11-arm64-2026-12-23",
        # container frame (harvest/prep-nixos-system.sh): the nixos/nix:latest image default
        # profile (16 packages) + ONE nix-env -iA call with 89 attrs = 37 frame attrs
        # (environment.corePackages + defaultPackages + network-interfaces corePackages) +
        # 47 system attrs (systemd, nixos-* tools, base.nix installer tools, filesystem tools)
        # + 5 doc attrs; nixpkgs-unstable channel 26.11, git ff8c1669a92f.  95 profile packages.
        "frame_packages": [
            # 37 frame attrs (container nix-frame-attrs.txt)
            "acl", "attr", "bashInteractive", "bzip2", "coreutils-full", "cpio", "curl",
            "diffutils", "findutils", "gawk", "getent", "getconf", "gnugrep", "gnupatch",
            "gnused", "gnutar", "gzip", "xz", "less", "libcap", "ncurses", "netcat", "mkpasswd",
            "procps", "su", "time", "util-linux", "which", "zstd", "perl", "rsync", "strace",
            "host", "hostname", "iproute2", "iputils", "nettools",
            # 47 system attrs (container nix-system-attrs.txt)
            "systemd", "nixos-rebuild", "nixos-install", "nixos-enter", "nixos-option",
            "nixos-build-vms", "w3m-nographics", "testdisk", "ms-sys", "efibootmgr", "efivar",
            "parted", "gptfdisk", "ddrescue", "ccrypt", "cryptsetup", "vim", "fuse3",
            "sshfs-fuse", "socat", "screen", "tcpdump", "sdparm", "hdparm", "smartmontools",
            "pciutils", "usbutils", "nvme-cli", "unzip", "zip", "jq", "e2fsprogs", "dosfstools",
            "xfsprogs", "btrfs-progs", "f2fs-tools", "ntfs3g", "cifs-utils", "shadow", "sudo",
            "dbus", "kmod", "logrotate", "file", "psmisc", "cronie", "gnupg",
            # the 7 image-default packages not already in the 37 frame attrs (the nixos/nix
            # image's default profile: nix-env -q on the container image) — attr names:
            # gitMinimal (name git-minimal-*), cacert (name nss-cacert-*)
            "gitMinimal", "iana-etc", "man-db", "nix", "cacert", "openssh", "wget",
        ],
        "doc_packages": ["man-pages", "texinfoInteractive", "bash-completion", "zsh", "fish"],
        "doc_package_versions_expected": {"man-pages": "6.20", "texinfo": "7.3",
                                          "bash-completion": "2.18.0", "zsh": "5.9.2",
                                          "fish": "4.9.3"},
        # nix has no doc-stripping: the docs come with the packages (share/man, share/info,
        # share/doc linked into /run/current-system/sw by environment.pathsToLink)
        "docs_suppression_file": None,
        # NixOS 26.11 aarch64 publishes ONLY install ISOs (releases.nixos.org: nixos-minimal +
        # nixos-graphical, 1.84 / 4.03 GB, sha256 pinned) — no cloud image, no qcow2, no OVA
        # — and Lima ships no nixos template.  The image is therefore built from the SAME
        # nixpkgs revision the container snapshot came from (26.11.2320.ff8c1669a92f) with
        # nixpkgs' own image builder (nixos/lib/make-disk-image.nix) and a default minimal
        # NixOS configuration (harvest/vm/nixos_img/configuration.nix): systemd-boot on the
        # ESP, ext4 root by label, systemd PID 1, growPartition, sshd + the Lima user.
        "local_image": {
            "image_file": "nixos-26.11.2320-aarch64-cloudimg-2026-12-26.qcow2",
            "resolved_by": "built-from-nixpkgs-system-closure",
            "release": "26.11.2320.ff8c1669a92f", "release_date": "2026-12-26",
            "source_tarball_url": "https://releases.nixos.org/nixos/26.11/nixos-26.11.2320.ff8c1669a92f/nixexprs.tar.xz",
            "source_tarball_mirror": "https://nix-releases.s3.amazonaws.com/nixos/26.11/nixos-26.11.2320.ff8c1669a92f/nixexprs.tar.xz",
            "source_tarball_file": "nixexprs-26.11.2320.ff8c1669a92f.tar.xz",
            "source_tarball_sha256": "83f014a327ca46babc95c3a8dd0bd04a042a3bd763b7a163d644e7d37d2752f7",
            "source_tarball_bytes": 43268176,
            "source_tarball_date": "2026-12-26",
            "builder": "harvest/vm/nixos_img_build.sh",
            "lima_user": {"name": "mds", "home": "/home/mds", "shell": "/run/current-system/sw/bin/bash"},
            "layout": "GPT: 260 MiB FAT32 ESP (systemd-boot: EFI/BOOT/BOOTAA64.EFI + EFI/systemd/systemd-bootaa64.efi, loader/entries/nixos.conf -> EFI/nixos/kernel.efi + initrd.efi, options init=/nix/store/...-nixos-system-nixos-26.11.2320.ff8c1669a92f/init) + 6 GiB ext4 root labelled nixos (growPartition/autoResize to Lima's 28 GiB disk); the closure is registered into the image's /nix/var/nix/db with `nix-env --store <root>` (the chroot store nixos-install uses); default minimal configuration.nix (no GUI, no desktop) at /etc/nixos/configuration.nix; systemd PID 1, sshd (key-only), DHCP, the Lima user mds (wheel, NOPASSWD sudo) with the host's Lima public key baked in /home/mds/.ssh/authorized_keys (no cloud-init), no ssh host keys / empty machine-id, root channel = the 26.11.2320.ff8c1669a92f nixpkgs source and nix.nixPath = it so nixos-rebuild works in the VM",
            "provenance": "official nixpkgs 26.11 channel (nixos-26.11.2320.ff8c1669a92f, git ff8c1669a92f2e940794464130164ea73ed8c9a6 — the container snapshot's channel revision): the system toplevel is built from that source inside the nixos/nix:latest container (closure from cache.nixos.org, nothing compiled) and the disk image is assembled by harvest/vm/nixos_img/assemble_image.sh (nix-env --store chroot store, systemd-boot on the ESP, mke2fs -d)",
            "rejected": "NixOS 26.11 aarch64 has no cloud/qcow2/OVA image — releases.nixos.org/nixos/26.11/nixos-26.11.2320.ff8c1669a92f/ carries only nixos-minimal-26.11.2320.ff8c1669a92f-aarch64-linux.iso (1842065408 B, sha256 eec62be2eeb9cb96eba5328bdeda56f22bc577de11b49fb349bb2b5214779cbd) and nixos-graphical-…-aarch64-linux.iso (4033630208 B) + nixexprs.tar.xz; Lima has no nixos template (/opt/homebrew/share/lima/templates)",
        },
    },
}


def now():
    return dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_file(path, bufsize=1 << 20):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(bufsize), b""):
            h.update(b)
    return h.hexdigest()


# --------------------------------------------------------------------------- template resolution
def find_template(name):
    for cand in (name, os.path.join("experimental", name), os.path.basename(name)):
        p = os.path.join(TEMPLATES, cand)
        if os.path.isfile(p):
            return p
    return None


def load_template_images(tpath, seen=None):
    """Collect the image list(s) of a Lima template, following its `base:` chain (base first)."""
    seen = seen or set()
    if tpath in seen:
        return []
    seen.add(tpath)
    txt = open(tpath, encoding="utf-8").read()
    doc = yaml.safe_load(txt) or {} if yaml else {}
    out = []
    if yaml:
        base = doc.get("base") or []
        if isinstance(base, str):
            base = [base]
        for b in base:
            if isinstance(b, str) and b.startswith("template:"):
                ref = b.split(":", 1)[1]
                if "_images/" in ref or not ref.endswith(".yaml"):
                    ref = ref if ref.endswith(".yaml") else ref + ".yaml"
                    p = find_template(ref.split("/")[-1]) if "_images/" not in ref else (
                        os.path.join(TEMPLATES, ref) if ref.endswith(".yaml") else os.path.join(TEMPLATES, ref + ".yaml"))
                else:
                    p = find_template(ref)
                if p and os.path.isfile(p):
                    out.extend(load_template_images(p, seen))
        out.extend(doc.get("images") or [])
    else:
        # minimal fallback parser (no PyYAML): base references + images block
        for m in re.finditer(r"^-\s*template:(\S+)", txt, re.M):
            ref = m.group(1)
            p = os.path.join(TEMPLATES, ref if ref.endswith(".yaml") else ref + ".yaml")
            if os.path.isfile(p):
                out.extend(load_template_images(p, seen))
        block = re.search(r"^images:\n((?:[ \t].*\n|\n)*)", txt, re.M)
        if block:
            for m in re.finditer(r"-\s*location:\s*\"?([^\s\"]+)\"?\s*\n\s*arch:\s*\"?([^\s\"]+)\"?\s*"
                                 r"(?:\n\s*digest:\s*\"?sha256:([0-9a-f]+)\"?)?", block.group(1)):
                out.append({"location": m.group(1), "arch": m.group(2),
                            **({"digest": "sha256:" + m.group(3)} if m.group(3) else {})})
    return out


def pick_image(images, arch=ARCH):
    cands = [im for im in images if (im.get("arch") or "").lower() in (arch, "arm64", "aarch64")]
    if not cands:
        raise SystemExit("no %s image in the template" % arch)
    # server variant preferred over minimal; arm64 cloud image preferred over other variants
    cands = [im for im in cands if (im.get("variant") or "server") != "minimal"] or cands
    dated = lambda u: release_of(u)[1] is not None  # noqa: E731  (release-YYYYMMDD or YYYYMMDD-NNNN)
    pinned = [im for im in cands if dated(im.get("location", "")) and im.get("digest")]
    if pinned:
        return pinned[0], "template-pinned"
    # unpinned: the latest fallback URL
    latest = [im for im in cands if not dated(im.get("location", ""))]
    if latest:
        return latest[0], "template-latest"
    return cands[0], "template"


def resolve_latest_url(url):
    """HEAD/redirect an unpinned release URL → the dated release URL it points at."""
    req = urllib.request.Request(url, method="HEAD")
    with urllib.request.urlopen(req, timeout=60) as r:
        final = r.geturl()
    return final


def download(url, dst):
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    tmp = dst + ".part"
    req = urllib.request.Request(url, headers={"User-Agent": "codex-engine-vmpin/1"})
    with urllib.request.urlopen(req, timeout=120) as r, open(tmp, "wb") as f:
        total = int(r.headers.get("Content-Length") or 0)
        done = 0
        while True:
            b = r.read(1 << 20)
            if not b:
                break
            f.write(b)
            done += len(b)
            if total and done % (128 << 20) < (1 << 20):
                print("  download %d/%d MiB" % (done >> 20, total >> 20), flush=True)
    os.replace(tmp, dst)
    return os.path.getsize(dst)


def load_pins():
    if os.path.isfile(PINS):
        return json.load(open(PINS))
    return {"protocol": "32 §2", "pins": {}}


def save_pins(d):
    d["updated_at"] = now()
    with open(PINS, "w") as f:
        json.dump(d, f, indent=1, sort_keys=True)
        f.write("\n")


def cmd_pin(family, update=False, no_download=False):
    cfg = FAMILIES.get(family)
    if cfg is None:
        # generic family config: `<distro>-<version>`
        distro = family.split("-")[0]
        cfg = {"distro": distro, "version": family.split("-", 1)[1] if "-" in family else "rolling",
               "owner": None, "template": family + ".yaml", "expected_version_id": None,
               "container_snapshot": None, "frame_packages": [], "doc_packages": []}
    tname = cfg["template"] if "template" in cfg else (family + ".yaml")
    tpath = find_template(tname) if (tname or not cfg.get("local_image")) else None
    if not tpath and not cfg.get("local_image"):
        raise SystemExit("no Lima template for %s (%s) under %s" % (family, tname, TEMPLATES))
    images = load_template_images(tpath) if tpath else []
    pins = load_pins()

    # ---- a family whose image is BUILT from an official rootfs tarball (archlinux, 2-R55):
    # the template's aarch64 entry is unusable, so the pin records the derived cloud image
    # (sha256 of the qcow2 Lima verifies) plus the source tarball URL + sha256 + builder.
    cfg_local = cfg.get("local_image")
    if cfg_local:
        local = os.path.join(IMAGES, cfg_local["image_file"])
        if not os.path.isfile(local):
            raise SystemExit("derived image missing: %s (build it with %s)"
                             % (local, cfg_local.get("builder")))
        src = os.path.join(IMAGES, cfg_local["source_tarball_file"])
        calc = sha256_file(local)
        old = pins["pins"].get(family)
        entry = {
            "family": family, "canonical": family, "lima_instance": "codex-" + family,
            "distro": cfg["distro"], "version": cfg["version"],
            "codename": cfg.get("codename"), "arch": ARCH, "owner": cfg.get("owner"),
            "template": tname, "template_abs": tpath,
            "resolved_by": cfg_local["resolved_by"],
            "image_url": cfg_local["source_tarball_url"], "image_file": cfg_local["image_file"],
            "sha256": calc, "size_bytes": os.path.getsize(local),
            "release": cfg_local["release"], "release_date": cfg_local["release_date"],
            "pinned_at": now()[:10], "expected_version_id": cfg.get("expected_version_id"),
            "container_snapshot": cfg.get("container_snapshot"),
            "frame_packages": cfg.get("frame_packages", []),
            "doc_packages": cfg.get("doc_packages", []),
            "doc_package_versions_expected": cfg.get("doc_package_versions_expected", {}),
            "docs_suppression_file": cfg.get("docs_suppression_file"),
            "local_path": os.path.relpath(local, REPO),
            "lima_user": cfg_local.get("lima_user"),
            "digest_source": "built-at-pin:sha256 of the derived qcow2 (Lima verifies this)",
            "built_image": {
                "builder": cfg_local["builder"], "layout": cfg_local["layout"],
                "provenance": cfg_local["provenance"], "rejected_template_image": cfg_local["rejected"],
                "source_tarball_url": cfg_local["source_tarball_url"],
                "source_tarball_mirror": cfg_local["source_tarball_mirror"],
                "source_tarball_sha256": cfg_local["source_tarball_sha256"],
                "source_tarball_bytes": cfg_local["source_tarball_bytes"],
                "source_tarball_date": cfg_local["source_tarball_date"],
                "source_tarball_cached": os.path.isfile(src),
                "source_tarball_verified": (os.path.isfile(src) and
                                            sha256_file(src) == cfg_local["source_tarball_sha256"]),
            },
        }
        if old and old.get("sha256") == calc and old.get("image_file") == entry["image_file"]:
            print("pin %s: unchanged (built image %s, sha256 %s…)" % (family, entry["release"], calc[:12]))
            entry = old
        else:
            pins["pins"][family] = entry
            save_pins(pins)
            print("pin %s: %s  sha256 %s  (%s)" % (family, entry["release"], calc[:16], entry["resolved_by"]))
        report(family, entry)
        return entry

    im, how = pick_image(images)
    url = im["location"]
    digest_raw = im.get("digest") or ""
    digest_alg = digest_raw.split(":", 1)[0] if ":" in digest_raw else "sha256"
    digest = digest_raw.split(":", 1)[1] if ":" in digest_raw else (digest_raw or None)

    pins = load_pins()
    old = pins["pins"].get(family)

    # an unpinned template URL is resolved to its dated release (deliberate, recorded)
    if release_of(url)[1] is None:
        final = resolve_latest_url(url)
        if release_of(final)[1] is not None:
            url = final
            how += "+resolved-dated"
        else:
            how += "+resolved"
    release, release_date = release_of(url)
    fname = os.path.basename(url)
    local = os.path.join(IMAGES, fname)

    pinned_ok = bool(old and old.get("image_url") == url and old.get("sha256") and
                     os.path.isfile(local) and sha256_file(local) == old["sha256"])
    if update and old and old.get("image_url") == url and not pinned_ok:
        pass
    if no_download and not os.path.isfile(local):
        raise SystemExit("image not cached and --no-download: " + local)

    if pinned_ok:
        print("pin %s: unchanged (%s, sha256 %s…)" % (family, release, old["sha256"][:12]))
        entry = old
        verified = True
    else:
        if update or not os.path.isfile(local) or (digest and sha256_file(local) != digest):
            if update and old and old.get("image_url") == url and os.path.isfile(local):
                # update means "re-resolve latest": drop the cache if the pin is being bumped
                pass
            size = download(url, local)
            print("  downloaded %s (%d MiB)" % (fname, size >> 20))
        calc = sha256_file(local)
        if digest:
            h = hashlib.new(digest_alg)
            with open(local, "rb") as _f:
                for _b in iter(lambda: _f.read(1 << 20), b""):
                    h.update(_b)
            if h.hexdigest() != digest:
                raise SystemExit("%s mismatch vs template digest for %s: %s != %s"
                                 % (digest_alg, fname, h.hexdigest(), digest))
        entry = {
            "family": family, "canonical": family, "lima_instance": "codex-" + family,
            "distro": cfg["distro"], "version": cfg["version"],
            "codename": cfg.get("codename"), "arch": ARCH, "owner": cfg.get("owner"),
            "template": tname, "template_abs": tpath, "resolved_by": how,
            "image_url": url, "image_file": fname, "sha256": calc,
            # the URL the template named (download.opensuse.org redirects to a rotating mirror;
            # the sha256 is the pin, the mirror only the fetch path)
            "template_url": im["location"],
            "size_bytes": os.path.getsize(local), "release": release, "release_date": release_date,
            "pinned_at": now()[:10], "expected_version_id": cfg.get("expected_version_id"),
            "container_snapshot": cfg.get("container_snapshot"),
            "container_snapshot_root": cfg.get("container_snapshot_root"),
            "frame_packages": cfg.get("frame_packages", []),
            "doc_packages": cfg.get("doc_packages", []),
            "doc_package_versions_expected": cfg.get("doc_package_versions_expected", {}),
            "docs_suppression_file": cfg.get("docs_suppression_file"),
            "local_path": os.path.relpath(local, REPO),
            "digest_source": ("lima-template:" + digest_alg) if digest else "computed-at-pin",
        }
        if old and (old.get("sha256") != calc or old.get("image_url") != url):
            hist = list(old.get("history") or [])
            hist.append({k: old.get(k) for k in ("image_url", "sha256", "release", "release_date", "pinned_at")})
            entry["history"] = hist
            entry["bumped_at"] = now()[:10]
        pins["pins"][family] = entry
        save_pins(pins)
        print("pin %s: %s  sha256 %s  (%s)" % (family, release, calc[:16], how))
    report(family, entry)
    return entry


def report(family, entry):
    os.makedirs(REPORT_DIR, exist_ok=True)
    p = os.path.join(REPORT_DIR, "VM-pin.json")
    d = json.load(open(p)) if os.path.isfile(p) else {"protocol": "32 §2", "round": "2-R52", "pins": {}}
    d["updated_at"] = now()
    d["pins"][family] = entry
    with open(p, "w") as f:
        json.dump(d, f, indent=1, sort_keys=True)
        f.write("\n")


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    p = sub.add_parser("pin")
    p.add_argument("family")
    p.add_argument("--update", action="store_true")
    p.add_argument("--no-download", action="store_true")
    s = sub.add_parser("show")
    s.add_argument("family", nargs="?")
    q = sub.add_parser("path")
    q.add_argument("family")
    v = sub.add_parser("verify")
    v.add_argument("family")
    a = ap.parse_args()
    if a.cmd == "pin":
        cmd_pin(a.family, a.update, a.no_download)
    elif a.cmd == "show":
        pins = load_pins()["pins"]
        for k, e in sorted(pins.items()):
            if not a.family or a.family == k:
                print(json.dumps(e, indent=1, sort_keys=True))
    elif a.cmd == "path":
        pins = load_pins()["pins"]
        print(os.path.join(REPO, pins[a.family]["local_path"]))
    elif a.cmd == "verify":
        pins = load_pins()["pins"]
        e = pins[a.family]
        path = os.path.join(REPO, e["local_path"])
        calc = sha256_file(path)
        ok = calc == e["sha256"]
        print(("OK " if ok else "FAIL ") + a.family + " sha256 " + calc)
        sys.exit(0 if ok else 1)


if __name__ == "__main__":
    main()
