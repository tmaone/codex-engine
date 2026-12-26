# harvest/vm/nixos_img/system.nix — the NixOS 26.11 aarch64 system toplevel (config.system.build.toplevel)
# of harvest/vm/nixos_img/configuration.nix, built from the container snapshot's nixpkgs
# revision (26.11.2320.ff8c1669a92f).  The disk image is assembled from this closure by
# nixos_img_build.sh (nix-env --store <staging>, systemd-boot on the ESP, mkfs.ext4 -d).
{
  nixpkgs ? <nixpkgs>,
  system ? "aarch64-linux",
}:
(import (nixpkgs + "/nixos") {
  configuration = ./configuration.nix;
  inherit system;
}).config.system.build.toplevel
