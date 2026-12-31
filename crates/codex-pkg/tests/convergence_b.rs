//! T171 convergence B — `writes[]` option metadata (R178) and the Nix installer status/offer.

use codex_pkg::{installer_status, parse_option_json, parse_writes};
use serde_json::json;

#[test]
fn option_json_carries_writes_metadata() {
    let document = json!({
        "programs.git.userName": {
            "type": "string",
            "default": "",
            "description": "Name in git commits",
            "declarations": ["nixpkgs/programs/git.nix:10"],
            "writes": ["/Users/me/.config/git/config"]
        },
        "services.syncthing": {
            "type": "bool",
            "writes": [
                {"kind": "plist", "target": "org.syncthing.syncthing", "value": "keepAlive"},
                {"kind": "file", "target": "/etc/syncthing.xml"}
            ]
        },
        "programs.bash": {"type": "bool"}
    });
    let records =
        parse_option_json(&document.to_string().into_bytes(), "options.json").expect("parse");
    assert_eq!(records.len(), 3);
    let git = records
        .iter()
        .find(|r| r.path == "programs.git.userName")
        .expect("git option");
    assert_eq!(git.writes.len(), 1);
    assert_eq!(git.writes[0].kind, "file");
    assert_eq!(git.writes[0].target, "/Users/me/.config/git/config");
    assert_eq!(
        git.option_source.as_deref(),
        Some("nixpkgs/programs/git.nix:10")
    );
    let syncthing = records
        .iter()
        .find(|r| r.path == "services.syncthing")
        .expect("syncthing option");
    assert_eq!(syncthing.writes.len(), 2);
    assert_eq!(syncthing.writes[0].kind, "plist");
    assert_eq!(syncthing.writes[0].target, "org.syncthing.syncthing");
    // an option without writes carries an explicit empty list (no false metadata)
    let bash = records
        .iter()
        .find(|r| r.path == "programs.bash")
        .expect("bash option");
    assert!(bash.writes.is_empty());
    // `writes[]` stays out of the serialized record when empty
    let text = serde_json::to_string(bash).expect("serialize");
    assert!(!text.contains("writes"), "{text}");
}

#[test]
fn writes_parsing_accepts_strings_and_objects_only() {
    let writes = parse_writes(
        &json!(["a", {"kind": "command", "target": "systemctl"}, {"no": "target"}, 5]),
    );
    assert_eq!(writes.len(), 2);
    assert_eq!(writes[0].target, "a");
    assert_eq!(writes[1].kind, "command");
    assert!(parse_writes(&json!("not a list")).is_empty());
}

#[test]
fn installer_offer_names_the_receipted_installer_when_nix_is_absent() {
    let dir = tempfile::tempdir().expect("tempdir");
    let empty = dir.path().to_string_lossy().to_string();
    let status = installer_status(&empty);
    assert_eq!(status["nix_present"], false);
    assert_eq!(status["state"], "absent");
    assert_eq!(status["offer"]["preferred"], "nix-installer");
    assert_eq!(status["offer"]["available"], false);
    assert_eq!(status["receipt_path"], "/nix/receipt.json");
    let argv = status["offer"]["argv"].as_array().expect("argv");
    assert_eq!(argv[0], "nix-installer");
    assert_eq!(argv[1], "install");
    assert!(
        status["offer"]["gate"]
            .as_str()
            .expect("gate")
            .contains("consent")
    );
    // with a nix on PATH there is no offer
    let bin = dir.path().join("bin");
    std::fs::create_dir_all(&bin).expect("mkdir");
    std::fs::write(bin.join("nix"), "#!/bin/sh\n").expect("write nix");
    let present = installer_status(&bin.to_string_lossy());
    assert_eq!(present["nix_present"], true);
    assert!(present["offer"].is_null());
}
