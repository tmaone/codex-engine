//! SR-13 / ORD-161 acceptance: the Nix reader across the board.
//!
//! 1. `codex get 'config."<fixture>.nix".services.nginx.enable'` resolves; a write is refused
//!    (read-only tier) and the file is unchanged;
//! 2. `pkg.nix.option.<path>.{type,default,example,source}` resolves from a fixture option module
//!    (the §13.8 parse step, no nixpkgs options.json needed);
//! 3. the host-family cells answer (`sys.nix.family` is one of the known families on this host);
//! 4. `bin` sees a nix-profile bin directory.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_codex");

const CONFIGURATION_NIX: &str = r#"{ config, pkgs, ... }:
{
  imports = [ ./hardware-configuration.nix ];
  services.nginx = {
    enable = true;
    package = pkgs.nginx;
  };
  programs.git.userName = "Ada Lovelace";
  boot.kernelParams = [ "quiet" "splash" ];
  system.stateVersion = "24.11";
}
"#;

const GIT_MODULE: &str = r#"{ config, lib, pkgs, ... }:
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
}
"#;

struct Env {
    _dir: TempDir,
    home: PathBuf,
    state: PathBuf,
    cache: PathBuf,
}

impl Env {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let home = dir.path().join("home");
        let state = dir.path().join("state");
        let cache = dir.path().join("cache");
        for path in [&home, &state, &cache] {
            fs::create_dir_all(path).expect("mkdir");
        }
        Self {
            _dir: dir,
            home,
            state,
            cache,
        }
    }

    fn file(&self, name: &str, content: &str) -> PathBuf {
        let path = self.home.join(name);
        fs::write(&path, content).expect("write fixture");
        path
    }

    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new(BIN)
            .args(args)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", &self.home)
            .env("XDG_CONFIG_HOME", self.home.join(".config"))
            .env("XDG_CACHE_HOME", &self.cache)
            .env("CODEX_STATE_DIR", &self.state)
            .env("CODEX_CACHE_DIR", &self.cache)
            .output()
            .expect("run codex")
    }

    fn ok_json(&self, args: &[&str]) -> Value {
        let out = self.run(args);
        assert!(
            out.status.success(),
            "codex {args:?} failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).unwrap_or_else(|error| {
            panic!(
                "codex {args:?}: not JSON ({error}): {}",
                String::from_utf8_lossy(&out.stdout)
            )
        })
    }
}

fn get_json(env: &Env, cell: &str) -> Value {
    let out = env.ok_json(&["get", cell, "--json"]);
    out["value"].clone()
}

#[test]
fn config_nix_resolves_read_only_and_a_write_is_refused() {
    let env = Env::new();
    let file = env.file("configuration.nix", CONFIGURATION_NIX);
    let address = |cell: &str| format!("config.\"{}\".{cell}", file.display());

    assert_eq!(
        get_json(&env, &address("services.nginx.enable")),
        Value::Bool(true)
    );
    assert_eq!(
        get_json(&env, &address("programs.git.userName")),
        Value::String("Ada Lovelace".to_string())
    );
    assert_eq!(
        get_json(&env, &address("boot.kernelParams")),
        serde_json::json!(["quiet", "splash"])
    );
    assert_eq!(
        get_json(&env, &address("system.stateVersion")),
        Value::String("24.11".to_string())
    );
    // the non-literal expression is the source text
    assert_eq!(
        get_json(&env, &address("services.nginx.package")),
        Value::String("pkgs.nginx".to_string())
    );

    // a write is refused by the read-only tier and the file does not change
    let out = env.run(&[
        "set",
        &address("services.nginx.enable"),
        "=",
        "false",
        "--json",
    ]);
    assert!(
        !out.status.success(),
        "a write into a .nix file must be refused"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("E_UNSUPPORTED_FORMAT") && stderr.contains("read-only"),
        "stderr: {stderr}"
    );
    assert_eq!(
        fs::read_to_string(&file).expect("read back"),
        CONFIGURATION_NIX,
        "the refused write must leave the file byte-identical"
    );
}

#[test]
fn pkg_nix_option_fields_resolve_from_a_module_fixture() {
    let env = Env::new();
    let module = env.file("git.nix", GIT_MODULE);
    let module_text = module.to_string_lossy().to_string();

    let records = env.ok_json(&[
        "pkg",
        "options",
        "--module",
        &module_text,
        "--ingest",
        "--json",
    ]);
    let records = records.as_array().expect("records array");
    assert_eq!(records.len(), 2);
    assert_eq!(records[0]["path"], "programs.git.userName");
    assert_eq!(records[0]["type"], "string");

    // the ingested records drive the pkg.nix.option.* cells
    assert_eq!(
        get_json(&env, "pkg.nix.option.programs.git.userName.type"),
        Value::String("string".to_string())
    );
    assert_eq!(
        get_json(&env, "pkg.nix.option.programs.git.userName.default"),
        Value::String("\"\"".to_string())
    );
    assert_eq!(
        get_json(&env, "pkg.nix.option.programs.git.userName.example"),
        Value::String("\"Ada Lovelace\"".to_string())
    );
    let source = get_json(&env, "pkg.nix.option.programs.git.userName.source");
    let source = source.as_str().expect("source string");
    assert!(
        source.ends_with("git.nix:3"),
        "source should name the mkOption line: {source}"
    );
    assert_eq!(
        get_json(&env, "pkg.nix.option.services.nginx.enable.type"),
        Value::String("bool".to_string())
    );
    let record = env.ok_json(&["get", "pkg.nix.option.programs.git.userName", "--json"]);
    assert_eq!(record["value"]["type"], "string");

    // the cache holds the ingested records as <path>.json
    let cache_file = env.cache.join("nix/options/programs.git.userName.json");
    assert!(Path::new(&cache_file).is_file(), "{}", cache_file.display());
}

#[test]
fn the_host_family_cells_answer() {
    let env = Env::new();
    let family = get_json(&env, "sys.nix.family");
    let family = family.as_str().expect("family string");
    assert!(
        [
            "nixos",
            "nix-darwin",
            "home-manager",
            "package-manager",
            "none"
        ]
        .contains(&family),
        "unexpected family `{family}`"
    );
    // the four booleans exist and the evidence list is a list
    for cell in [
        "sys.nix.nixos",
        "sys.nix.nix_darwin",
        "sys.nix.home_manager",
        "sys.nix.package_manager",
    ] {
        let value = get_json(&env, cell);
        assert!(value.is_boolean(), "{cell} = {value}");
    }
    assert!(get_json(&env, "sys.nix.evidence").is_array());
}

#[test]
fn bin_sees_a_nix_profile_bin_directory() {
    let env = Env::new();
    let profile_bin = env.home.join(".nix-profile/bin");
    fs::create_dir_all(&profile_bin).expect("profile bin");
    let tool = profile_bin.join("nix-profile-tool");
    fs::write(&tool, "#!/bin/sh\nexit 0\n").expect("tool");
    fs::set_permissions(&tool, fs::Permissions::from_mode(0o755)).expect("chmod");

    // PATH does not contain the profile bin: the nix profile directories of §7.3 add it
    let value = get_json(&env, "bin.nix-profile-tool");
    let text = value.to_string();
    assert!(
        text.contains("nix-profile-tool"),
        "bin.nix-profile-tool = {text}"
    );
}
