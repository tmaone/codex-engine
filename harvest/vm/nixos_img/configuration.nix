# harvest/vm/nixos_img/configuration.nix — the NixOS 26.11 configuration of the codex-nixos VM
# snapshot (2-R59).  A default minimal NixOS (the nixos-generate-config result: systemd-boot on
# the ESP, ext4 root by label, DHCP, sshd, no GUI, no desktop) plus the three things a headless
# Lima guest needs: the Lima user with the host's public key, passwordless sudo for wheel, and a
# usable <nixpkgs> in the running system (the store path of the nixpkgs this image was built
# from — 26.11.2320.ff8c1669a92f, the container snapshot's channel revision) so that
# `nixos-rebuild` works inside the VM with no network channel.
{ config, lib, pkgs, ... }:

{
  nixpkgs.hostPlatform = "aarch64-linux";
  system.stateVersion = "26.11";

  # ---- boot: UEFI (systemd-boot on the ESP), ext4 root by label -------------------
  boot.loader.systemd-boot.enable = true;
  boot.loader.efi.canTouchEfiVariables = true;
  boot.growPartition = true;
  boot.kernelParams = [ "console=ttyAMA0" "console=hvc0" ];

  fileSystems."/" = {
    device = "/dev/disk/by-label/nixos";
    fsType = "ext4";
    autoResize = true;
  };
  fileSystems."/boot" = {
    device = "/dev/disk/by-label/ESP";
    fsType = "vfat";
  };

  # ---- network (default: dhcpcd on the virtio NIC) --------------------------------
  networking.hostName = "nixos";
  networking.useDHCP = true;

  time.timeZone = "UTC";
  i18n.defaultLocale = "C.UTF-8";

  # ---- sshd: key-only, no root login (the Lima guest user only) ------------------
  services.openssh = {
    enable = true;
    settings = {
      PasswordAuthentication = false;
      KbdInteractiveAuthentication = false;
      PermitRootLogin = "no";
    };
  };

  # ---- the Lima guest user (the host's Lima public key, baked) ---------------------
  # NixOS normal users need uid >= 1000, so the baked user is 1000; Lima's cloud-config asks
  # for uid 501 and cloud-init runs `usermod -u 501` at first boot (harmless, /home/mds empty)
  users.users.mds = {
    isNormalUser = true;
    description = "Lima guest user";
    extraGroups = [ "wheel" ];
    shell = pkgs.bashInteractive;
    openssh.authorizedKeys.keys = [
      "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFWPhMxne/Cqz/e7jrjDzhac0eMSTRM50ntDiXYYYMYN lima"
    ];
  };
  security.sudo.wheelNeedsPassword = false;

  # ---- Lima drives a guest through cloud-init: the cidata ISO (NoCloud datasource) carries
  # the user-data (users / ssh keys, write_files -> the per-boot script that runs
  # /mnt/lima-cidata/boot.sh) and meta-data (instance-id).  NixOS keeps its own DHCP, so
  # cloud-init's network module stays off.  A default NixOS has no cloud-init; this is what
  # makes the image a Lima guest.
  services.cloud-init = {
    enable = true;
    network.enable = false;
    settings = {
      datasource_list = [ "NoCloud" ];
    };
  };

  # ---- nix: flakes/nix-command for provisioning, <nixpkgs> = the build nixpkgs -----
  nix.settings.experimental-features = [ "nix-command" "flakes" ];
  nix.settings.trusted-users = [ "root" "mds" ];
  nix.nixPath = [ "nixpkgs=${pkgs.path}" "nixos-config=/etc/nixos/configuration.nix" ];

  # ---- documentation corpora in the system path: the same trees the container prep
  # copied out of the profile ($PROFILE/share/{man,info,doc,bash-completion,zsh,fish}).
  # NixOS links /share/man, /share/info, /share/doc by default (documentation.*),
  # /share/zsh by programs.zsh.enableCompletion; add the completion trees explicitly so
  # the VM's doc corpus is comparable with the container snapshot.
  environment.pathsToLink = [ "/share/bash-completion" "/share/zsh" "/share/fish"
                              "/share/doc-base" "/share/help" "/share/man" "/share/info"
                              "/share/doc" ];

  # ---- Lima: its SSH probe and provisioning scripts run `/bin/bash -c` in the guest, but a
  # default NixOS only creates /bin/sh (environment.binsh).  Expose the system bash at
  # /bin/bash (the image build also creates the symlink in the staging root, so it exists at
  # first boot).
  systemd.tmpfiles.rules = [ "L+ /bin/bash - - - - /run/current-system/sw/bin/bash" ];

  # ---- packages: the default minimal system (environment.corePackages +
  # defaultPackages).  The container-frame packages are added by the provision stage
  # (harvest/vm/in_vm_provision.sh, nix branch) — this file is also the image's
  # /etc/nixos/configuration.nix, so `nixos-rebuild switch` in the VM builds from it.
  environment.systemPackages = [ ];
}
