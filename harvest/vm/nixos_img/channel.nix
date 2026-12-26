# harvest/vm/nixos_img/channel.nix — the NixOS channel profile for the image: channels/nixos ->
# the pinned nixpkgs source (26.11.2320.ff8c1669a92f).  What nixos-install's channel copy
# produces; <nixpkgs> resolves to it via /root/.nix-defexpr/channels.
{ nixpkgs ? <nixpkgs> }:
let
  src = nixpkgs;
in
(import nixpkgs { }).runCommand "channels" { } ''
  mkdir -p $out
  ln -s ${src} $out/nixos
''
