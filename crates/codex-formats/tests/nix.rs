//! SR-13 / ORD-161 — the read-only `tree-sitter-nix` reader tier in `codex-formats`.
//!
//! The corpus below is the parse-rate measurement of the RESULT: how many fixture `.nix` files
//! parse without tree-sitter error nodes (tolerant-outer: a file with errors still yields the
//! well-formed bindings of its attribute set).

use codex_formats::{Adapter, Confidence, NixAdapter};
use codex_proto::{DataValue, ErrorCode};

const NIXOS_CONFIG: &str = r#"{ config, pkgs, ... }:
{
  imports = [ ./hardware-configuration.nix ./modules/nginx.nix ];
  services.nginx = {
    enable = true;
    package = pkgs.nginx;
  };
  programs.git.userName = "Ada Lovelace";
  boot.kernelParams = [ "quiet" "splash" ];
  environment.variables.EDITOR = "vim";
  system.stateVersion = "24.11";
}
"#;

const DARWIN_CONFIG: &str = r#"{ pkgs, ... }:
{
  services.nix-daemon.enable = true;
  programs.fish.enable = true;
  environment.systemPackages = [ pkgs.git pkgs.ripgrep ];
  system.stateVersion = 5;
}
"#;

const HOME_MODULE: &str = r#"{ config, lib, pkgs, ... }:
{
  programs.git = {
    enable = true;
    userName = "Ada Lovelace";
    extraConfig = { init.defaultBranch = "main"; };
  };
  home.stateVersion = "24.11";
}
"#;

const FLAKE: &str = r#"{
  description = "example flake";
  inputs = { nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable"; };
  outputs = { self, nixpkgs }: {
    nixosConfigurations.machine = nixpkgs.lib.nixosSystem { system = "x86_64-linux"; };
    homeConfigurations.ada = self.homeManagerConfiguration { };
  };
}
"#;

const SHELL_NIX: &str = r#"{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  buildInputs = [ pkgs.git pkgs.ripgrep ];
}
"#;

const DEFAULT_NIX: &str = r#"{ pkgs ? import <nixpkgs> {} }:
{
  myPackage = pkgs.stdenv.mkDerivation {
    pname = "example";
    version = "1.0";
    src = ./.;
  };
}
"#;

const MODULE_WITH_OPTIONS: &str = r#"{ config, lib, pkgs, ... }:
{
  options.programs.git.userName = lib.mkOption {
    type = lib.types.str;
    default = "";
    example = "Ada Lovelace";
    description = "The user name used in Git commits.";
  };
  options.services.nginx.enable = lib.mkOption {
    type = lib.types.bool;
    default = false;
    description = "Whether to enable the nginx web server.";
  };
  config.services.nginx.enable = lib.mkIf config.services.nginx.enable (lib.mkMerge [ { } ]);
}
"#;

const LET_IN: &str = r#"let
  greeting = "hello";
in
{
  environment.variables.GREETING = greeting;
  home.file.".config/x".text = ''
    line one
    line two
  '';
}
"#;

const BROKEN_MISSING_SEMICOLON: &str = r#"{ pkgs, ... }:
{
  services.nginx.enable = true
  programs.git.userName = "Ada";
}
"#;

const BROKEN_TRUNCATED: &str = r#"{ pkgs, ... }:
{
  services.nginx = {
    enable = true;
"#;

const COMMENTS_AND_INHERIT: &str = r#"# a comment
{ config, lib, pkgs, ... }:
{
  # a second comment
  inherit (pkgs) hello;
  environment.systemPackages = [ hello ];
  boot.kernel.sysctl."net.ipv4.ip_forward" = 1;
}
"#;

const EMPTY: &str = "";

const CORPUS: [(&str, &str, bool); 13] = [
    ("nixos-configuration.nix", NIXOS_CONFIG, true),
    ("darwin-configuration.nix", DARWIN_CONFIG, true),
    ("home.nix", HOME_MODULE, true),
    ("flake.nix", FLAKE, true),
    ("shell.nix", SHELL_NIX, true),
    ("default.nix", DEFAULT_NIX, true),
    ("module-with-options.nix", MODULE_WITH_OPTIONS, true),
    ("let-in.nix", LET_IN, true),
    (
        "broken-missing-semicolon.nix",
        BROKEN_MISSING_SEMICOLON,
        false,
    ),
    ("broken-truncated.nix", BROKEN_TRUNCATED, false),
    ("comments-inherit.nix", COMMENTS_AND_INHERIT, true),
    ("empty.nix", EMPTY, true),
    ("one-expression.nix", "1 + 1\n", true),
];

#[test]
fn parse_rate_on_the_fixture_corpus() {
    let adapter = NixAdapter::new();
    let mut clean = 0usize;
    for (name, source, expect_clean) in CORPUS {
        let document = adapter
            .parse(source.as_bytes())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let structure = codex_formats::nix::analyze(source.as_bytes()).expect("analyze");
        if !structure.has_error {
            clean += 1;
        }
        assert_eq!(structure.has_error, !expect_clean, "{name}: error state");
        // never panics: the document exists for every corpus file
        let _ = document.value();
    }
    // the parse rate: 11 of 13 files are clean (the two broken files are tolerated, not refused)
    assert_eq!(clean, 11, "clean parse rate changed");
    assert_eq!(CORPUS.len(), 13);
}

#[test]
fn the_value_view_of_a_nixos_configuration() {
    let adapter = NixAdapter::new();
    let document = adapter.parse(NIXOS_CONFIG.as_bytes()).expect("parse");
    let DataValue::Map(root) = document.value() else {
        panic!("expected an attribute set value");
    };
    let nested = |path: &[&str]| -> Option<&DataValue> {
        let mut current = document.value();
        for key in path {
            let DataValue::Map(map) = current else {
                return None;
            };
            current = map.get(key)?;
        }
        Some(current)
    };
    assert_eq!(
        nested(&["services", "nginx", "enable"]),
        Some(&DataValue::Bool(true))
    );
    assert_eq!(
        nested(&["programs", "git", "userName"]),
        Some(&DataValue::Str("Ada Lovelace".to_string()))
    );
    assert_eq!(
        nested(&["environment", "variables", "EDITOR"]),
        Some(&DataValue::Str("vim".to_string()))
    );
    let _ = root;
    assert_eq!(
        nested(&["boot", "kernelParams"]),
        Some(&DataValue::List(vec![
            DataValue::Str("quiet".to_string()),
            DataValue::Str("splash".to_string())
        ]))
    );
    assert!(matches!(nested(&["imports"]), Some(DataValue::List(_))));
    assert_eq!(
        nested(&["system", "stateVersion"]),
        Some(&DataValue::Str("24.11".to_string()))
    );
}

#[test]
fn the_value_view_keeps_nonliteral_expressions_as_source_text() {
    let adapter = NixAdapter::new();
    let document = adapter.parse(NIXOS_CONFIG.as_bytes()).expect("parse");
    let DataValue::Map(root) = document.value() else {
        panic!("map");
    };
    let Some(DataValue::Map(services)) = root.get("services") else {
        panic!("services map");
    };
    let Some(DataValue::Map(nginx)) = services.get("nginx") else {
        panic!("services.nginx map");
    };
    assert_eq!(
        nginx.get("package"),
        Some(&DataValue::Str("pkgs.nginx".to_string()))
    );
}

#[test]
fn the_cst_carries_spans_for_attrpath_bindings() {
    let adapter = NixAdapter::new();
    let document = adapter.parse(NIXOS_CONFIG.as_bytes()).expect("parse");
    let root = &document.cst().root;
    // services is a synthesized object member (services.nginx.enable = true)
    let services = root
        .children
        .iter()
        .find(|node| node.name.as_deref() == Some("services"))
        .expect("services member");
    let nginx = services.children[0]
        .children
        .iter()
        .find(|node| node.name.as_deref() == Some("nginx"))
        .expect("nginx member");
    let enable = nginx.children[0]
        .children
        .iter()
        .find(|node| node.name.as_deref() == Some("enable"))
        .expect("enable member");
    let text =
        std::str::from_utf8(&document.bytes()[enable.span.start..enable.span.end]).expect("utf8");
    assert!(text.contains("enable = true"), "{text}");
    // every member span is inside the file
    assert!(enable.span.end <= document.bytes().len());
    assert!(enable.span.end > enable.span.start);
}

#[test]
fn the_reader_is_typed_and_read_only() {
    let adapter = NixAdapter::new();
    assert_eq!(adapter.id(), "nix");
    assert_eq!(
        adapter.sniff(b"{ a = 1; }", Some(".nix")),
        Confidence::Strong
    );
    assert_eq!(adapter.sniff(b"{ a = 1; }", Some(".json")), Confidence::No);
    let caps = adapter.capabilities();
    assert!(!caps.writable, "the nix reader must be read-only (SR-13)");
    assert!(caps.needs_cst);

    let document = adapter.parse(NIXOS_CONFIG.as_bytes()).expect("parse");
    let target: codex_proto::CellPath = "root.services.nginx.enable".parse().expect("path");
    let error = adapter
        .plan(
            &document,
            &target,
            codex_formats::Op::Set,
            &DataValue::Bool(false),
        )
        .expect_err("plan must refuse");
    assert!(
        matches!(&error, codex_proto::CodexError::Coded(payload) if payload.code == ErrorCode::Unsupported),
        "expected E_UNSUPPORTED, got {error}"
    );
    assert!(
        error.to_string().to_lowercase().contains("read-only"),
        "{error}"
    );

    // non-UTF-8 is a typed error
    let error = adapter.parse(&[0xff, 0xfe, 0x00]).expect_err("encoding");
    assert!(
        matches!(&error, codex_proto::CodexError::Coded(payload) if payload.code == ErrorCode::Encoding),
        "{error}"
    );
}

#[test]
fn a_broken_file_still_yields_its_well_formed_bindings() {
    let adapter = NixAdapter::new();
    let document = adapter
        .parse(BROKEN_MISSING_SEMICOLON.as_bytes())
        .expect("tolerant parse");
    let structure =
        codex_formats::nix::analyze(BROKEN_MISSING_SEMICOLON.as_bytes()).expect("analyze");
    assert!(structure.has_error);
    assert!(structure.error_count >= 1);
    assert!(
        matches!(document.value(), DataValue::Map(_) | DataValue::Str(_)),
        "a broken file still yields a document"
    );
}

#[test]
fn the_structure_collects_options_imports_and_combinators() {
    let structure = codex_formats::nix::analyze(MODULE_WITH_OPTIONS.as_bytes()).expect("analyze");
    assert_eq!(structure.options.len(), 2);
    let git = &structure.options[0];
    assert_eq!(git.path, "programs.git.userName");
    assert_eq!(git.option_type, "string");
    assert_eq!(git.default.as_deref(), Some("\"\""));
    assert_eq!(git.example.as_deref(), Some("\"Ada Lovelace\""));
    assert_eq!(
        git.description.as_deref(),
        Some("The user name used in Git commits.")
    );
    let nginx = &structure.options[1];
    assert_eq!(nginx.path, "services.nginx.enable");
    assert_eq!(nginx.option_type, "bool");
    assert_eq!(nginx.default.as_deref(), Some("false"));
    assert_eq!(structure.mk_if, 1);
    assert_eq!(structure.mk_merge, 1);
    assert_eq!(structure.family_hint(), "nixos+home-manager");

    let structure = codex_formats::nix::analyze(NIXOS_CONFIG.as_bytes()).expect("analyze");
    assert_eq!(
        structure.imports,
        vec!["./hardware-configuration.nix", "./modules/nginx.nix"]
    );
    assert_eq!(structure.bindings, 8);

    let structure = codex_formats::nix::analyze(LET_IN.as_bytes()).expect("analyze");
    assert_eq!(structure.let_ins, 1);
    assert!(structure.strings >= 1);
}

#[test]
fn strings_decode_escapes_and_keep_interpolation_verbatim() {
    let source = "{ a = \"line\\nbreak\"; b = \"hi ${name}\"; c = \"quote\\\"end\"; }\n";
    let adapter = NixAdapter::new();
    let document = adapter.parse(source.as_bytes()).expect("parse");
    let DataValue::Map(root) = document.value() else {
        panic!("map");
    };
    assert_eq!(
        root.get("a"),
        Some(&DataValue::Str("line\nbreak".to_string()))
    );
    assert_eq!(
        root.get("b"),
        Some(&DataValue::Str("hi ${name}".to_string()))
    );
    assert_eq!(
        root.get("c"),
        Some(&DataValue::Str("quote\"end".to_string()))
    );
}
