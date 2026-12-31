//! SR-13 / ORD-161 — the nix host family and the read-only `config."<file>.nix"` view
//! (`codex_graph::{nix, sys, config}` resolvers).

use std::fs;
use std::path::PathBuf;

use codex_graph::nix::{ConfigViewResolver, NixHost, NixProbe, SysResolver, profile_bins_for};
use codex_graph::{BinResolver, Resolver};
use codex_proto::{CellPath, DataValue, Facet};
use tempfile::TempDir;

fn path(text: &str) -> CellPath {
    text.parse().expect("cell path")
}

fn touch(path: &PathBuf) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(path, "").expect("write");
}

#[test]
fn a_nixos_fixture_reports_the_nixos_family() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    let home = dir.path().join("home");
    touch(&root.join("etc/NIXOS"));
    touch(&root.join("nix/var/nix/profiles/system"));
    fs::create_dir_all(root.join("etc")).expect("etc");
    fs::write(
        root.join("etc/os-release"),
        "ID=nixos\nVERSION_ID=\"24.11\"\n",
    )
    .expect("os-release");
    let mut probe = NixProbe::empty(&root, &home);
    probe.os_release = Some("ID=nixos\nVERSION_ID=\"24.11\"\n".to_string());
    let host = probe.detect();
    assert_eq!(host.family, "nixos");
    assert!(host.nixos && !host.nix_darwin && !host.home_manager);
    assert!(host.evidence.iter().any(|line| line.contains("etc/NIXOS")));
    assert!(host.evidence.iter().any(|line| line.contains("ID=nixos")));

    // the cells: sys.nix.family through the resolver
    let resolver = SysResolver::new(host);
    let cell = resolver.resolve(&path("sys.nix.family")).expect("resolve");
    assert_eq!(
        cell.facets.value(Facet::Value),
        Some(&DataValue::Str("nixos".into()))
    );
    let nixos = resolver.resolve(&path("sys.nix.nixos")).expect("resolve");
    assert_eq!(
        nixos.facets.value(Facet::Value),
        Some(&DataValue::Bool(true))
    );
    let evidence = resolver.children(&path("sys.nix")).expect("children");
    assert!(
        evidence
            .iter()
            .any(|cell| cell.path.to_string().ends_with(".family"))
    );
}

#[test]
fn a_darwin_fixture_reports_the_nix_darwin_family() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    let home = dir.path().join("home");
    touch(&root.join("run/current-system/sw/bin/darwin-rebuild"));
    touch(&root.join("etc/os-release"));
    fs::write(root.join("etc/os-release"), "ID=nixos\n").expect("os-release");
    let probe = NixProbe::empty(&root, &home);
    let host = probe.detect();
    assert_eq!(host.family, "nix-darwin");
    assert!(host.nix_darwin && !host.nixos);
    assert!(
        host.evidence
            .iter()
            .any(|line| line.contains("darwin-rebuild"))
    );
}

#[test]
fn a_home_manager_fixture_reports_home_manager_or_below() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    let home = dir.path().join("home");
    touch(&home.join(".local/state/home-manager"));
    let host = NixProbe::empty(&root, &home).detect();
    assert_eq!(host.family, "home-manager");
    assert!(host.home_manager);

    // a flake declaring homeConfigurations is enough on its own
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    let home = dir.path().join("home");
    let flake = home.join(".config/home-manager/flake.nix");
    if let Some(parent) = flake.parent() {
        fs::create_dir_all(parent).expect("parent");
    }
    fs::write(
        &flake,
        "{ outputs = { self }: { homeConfigurations.ada = { }; }; }\n",
    )
    .expect("write");
    let host = NixProbe::empty(&root, &home).detect();
    assert_eq!(host.family, "home-manager");
    assert!(
        host.evidence
            .iter()
            .any(|line| line.contains("homeConfigurations"))
    );
}

#[test]
fn a_package_manager_only_host_and_an_empty_host() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    let home = dir.path().join("home");
    let bin = dir.path().join("pathbin");
    touch(&bin.join("nix"));
    let probe = NixProbe::empty(&root, &home).with_path(vec![bin]);
    let host = probe.detect();
    assert_eq!(host.family, "package-manager");
    assert!(host.package_manager);

    let empty = NixProbe::empty(&root, &home).detect();
    assert_eq!(empty.family, "none");
    assert_eq!(empty, NixHost::default());
    let resolver = SysResolver::new(empty);
    let cell = resolver.resolve(&path("sys.nix.family")).expect("resolve");
    assert_eq!(
        cell.facets.value(Facet::Value),
        Some(&DataValue::Str("none".into()))
    );
}

#[test]
fn nix_profile_bin_directories_are_part_of_the_bin_scan() {
    let dir = TempDir::new().expect("tempdir");
    let root = dir.path().join("root");
    let home = dir.path().join("home");
    touch(&root.join("run/current-system/sw/bin/system-tool"));
    touch(&home.join(".nix-profile/bin/profile-tool"));
    // make them executable
    use std::os::unix::fs::PermissionsExt;
    for tool in [
        root.join("run/current-system/sw/bin/system-tool"),
        home.join(".nix-profile/bin/profile-tool"),
    ] {
        fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("chmod");
    }
    let bins = profile_bins_for(&root, &home);
    assert_eq!(bins.len(), 2, "{bins:?}");

    let resolver = BinResolver::new(bins);
    assert!(resolver.lookup("profile-tool").is_some());
    assert!(resolver.lookup("system-tool").is_some());
}

#[test]
fn the_config_view_resolves_a_nix_file_read_only() {
    let dir = TempDir::new().expect("tempdir");
    let file = dir.path().join("configuration.nix");
    fs::write(
        &file,
        "{ config, pkgs, ... }:\n{\n  services.nginx = {\n    enable = true;\n    package = pkgs.nginx;\n  };\n  programs.git.userName = \"Ada Lovelace\";\n}\n",
    )
    .expect("write");
    let resolver = ConfigViewResolver::new();
    let enable = resolver
        .resolve(&path(&format!(
            "config.\"{}\".services.nginx.enable",
            file.display()
        )))
        .expect("resolve enable");
    assert_eq!(
        enable.facets.value(Facet::Value),
        Some(&DataValue::Bool(true))
    );

    let user = resolver
        .resolve(&path(&format!(
            "config.\"{}\".programs.git.userName",
            file.display()
        )))
        .expect("resolve userName");
    assert_eq!(
        user.facets.value(Facet::Value),
        Some(&DataValue::Str("Ada Lovelace".into()))
    );

    let nginx = path(&format!("config.\"{}\".services.nginx", file.display()));
    let children = resolver.children(&nginx).expect("children");
    let names: Vec<String> = children
        .iter()
        .filter_map(|cell| {
            cell.path.segments.last().and_then(|s| match &s.kind {
                codex_proto::SegmentKind::Key(name) => Some(name.clone()),
                _ => None,
            })
        })
        .collect();
    assert_eq!(names, vec!["enable".to_string(), "package".to_string()]);

    // a missing key is NotFound with candidates
    let error = resolver
        .resolve(&path(&format!(
            "config.\"{}\".services.nginx.missing",
            file.display()
        )))
        .expect_err("missing key");
    assert!(
        matches!(error, codex_proto::CodexError::NotFound { .. }),
        "{error}"
    );
}

#[test]
fn a_config_view_on_a_toml_file_still_works_through_the_same_reader_seam() {
    let dir = TempDir::new().expect("tempdir");
    let file = dir.path().join("app.toml");
    fs::write(&file, "[daemon]\nport = 7077\n").expect("write");
    let resolver = ConfigViewResolver::new();
    let cell = resolver
        .resolve(&path(&format!("config.\"{}\".daemon.port", file.display())))
        .expect("resolve");
    assert_eq!(cell.facets.value(Facet::Value), Some(&DataValue::Int(7077)));
}
