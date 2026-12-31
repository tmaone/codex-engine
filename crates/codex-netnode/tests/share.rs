//! Library-level checks for the part-B primitives: the 128 KiB block list and BLAKE3 root, the
//! per-share key (encrypt / authenticate / decrypt), conflict-copy naming, the manifest that never
//! carries the local path, and a bundle stored and run from disk.

use std::collections::BTreeMap;
use std::path::PathBuf;

use codex_netnode::bundle::{self, Bundle};
use codex_netnode::share::{self, FileEntry, Share};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("netnode-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch dir");
    dir
}

#[test]
fn blocks_are_128k_and_the_root_is_blake3() {
    let data: Vec<u8> = (0..300_000u32).map(|n| (n % 251) as u8).collect();
    let blocks = share::blocks_of(&data);
    assert_eq!(blocks.len(), 3);
    assert_eq!(blocks[0].len(), share::BLOCK_SIZE);
    assert_eq!(blocks[2].len(), 300_000 - 2 * share::BLOCK_SIZE);
    let id = share::block_id(blocks[0]);
    assert!(id.starts_with("b3:"));
    assert_eq!(share::block_hex(&id).len(), 64);
    assert_eq!(
        share::root_of(&data),
        blake3::hash(&data).to_hex().to_string()
    );
    // a single changed block changes only its own hash
    let mut other = blocks[1].to_vec();
    other[0] ^= 0xff;
    assert_eq!(share::block_id(blocks[0]), id);
    assert_ne!(share::block_id(&other), share::block_id(blocks[1]));
}

#[test]
fn the_share_key_encrypts_and_authenticates() {
    let key = share::new_key().expect("key");
    assert_ne!(key, share::new_key().expect("key"));
    let plaintext = b"TOKEN=alpha-secret-value";
    let sealed = share::encrypt(&key, plaintext).expect("encrypt");
    assert!(sealed.len() > plaintext.len());
    assert!(
        !sealed
            .windows(plaintext.len())
            .any(|window| window == plaintext)
    );
    assert_eq!(share::decrypt(&key, &sealed).expect("decrypt"), plaintext);
    // tampering breaks the keyed tag
    let mut tampered = sealed.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0x01;
    assert!(share::decrypt(&key, &tampered).is_err());
    // another key does not authenticate it
    let other = share::new_key().expect("key");
    assert!(share::decrypt(&other, &sealed).is_err());
    // a short payload is rejected
    assert!(share::decrypt(&key, b"short").is_err());
}

#[test]
fn conflict_copies_carry_the_node_and_epoch() {
    assert_eq!(
        share::conflict_copy("notes.txt", "abcd1234", 7),
        "notes.txt.conflict-abcd1234-7"
    );
    let share_object = Share {
        name: "proj".to_string(),
        kind: "files".to_string(),
        paths: Vec::new(),
        require_replicas: 0,
        mode: "sync".to_string(),
        visibility: "private".to_string(),
        members: vec!["node-a".to_string()],
        mirrors: vec![],
        mirror: false,
        path: "/local/only/path".to_string(),
        files: BTreeMap::new(),
        epoch: 3,
        history: vec![],
        conflicts: vec![],
        ignore: vec![],
        versioning: "keep-conflicts".to_string(),
        key: "AAAA".to_string(),
        base: BTreeMap::new(),
        tombstones: BTreeMap::new(),
    };
    assert!(share_object.confidential());
    assert!(share_object.can_publish());
    let with_key = share::manifest_json(&share_object, true);
    assert_eq!(with_key["key"], "AAAA");
    assert!(with_key["path"].is_null());
    let without_key = share::manifest_json(&share_object, false);
    assert!(without_key["key"].is_null());
    let graph = share_object.to_json();
    assert_eq!(graph["confidential"], true);
    assert_eq!(graph["path"], "/local/only/path");
}

#[test]
fn a_bundle_stores_and_runs_from_disk() {
    let dir = scratch("bundle");
    let state = scratch("bundle-state");
    std::fs::write(dir.join("run.sh"), "wc -l < data.txt | tr -d ' '\n").expect("entry");
    std::fs::write(dir.join("data.txt"), "a\nb\nc\nd\n").expect("data");
    let bundle = Bundle::from_dir("b1", &dir, "run.sh").expect("bundle");
    assert_eq!(bundle.files.len(), 2);
    bundle::store(&state, &bundle).expect("store");
    let loaded = bundle::load(&state, "b1").expect("load").expect("present");
    assert_eq!(
        loaded.files.get("data.txt").map(String::as_str),
        Some("a\nb\nc\nd\n")
    );
    let output = bundle::run(&state, "b1", "run.sh").expect("run");
    assert_eq!(output["exit"], 0);
    assert_eq!(output["stdout"].as_str().map(str::trim), Some("4"));
    // a missing entry or a path that escapes the bundle is an error
    assert!(bundle::run(&state, "b1", "missing.sh").is_err());
    let mut escaping = bundle.clone();
    escaping
        .files
        .insert("../escape.txt".to_string(), "x".to_string());
    assert!(bundle::store(&state, &escaping).is_err());
    let mut bad = bundle.clone();
    bad.id = "not/ok".to_string();
    assert!(bundle::store(&state, &bad).is_err());
    // from_dir refuses a directory without the entry script
    assert!(Bundle::from_dir("b2", &dir, "nope.sh").is_err());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&state);
}

#[test]
fn a_file_entry_round_trips_through_serde() {
    let entry = FileEntry {
        path: "notes.txt".to_string(),
        hash: "abc".to_string(),
        size: 3,
        mtime: 1,
        kind: "file".to_string(),
        blocks: vec!["b3:aa".to_string()],
    };
    let text = serde_json::to_string(&entry).expect("json");
    let back: FileEntry = serde_json::from_str(&text).expect("parse");
    assert_eq!(back, entry);
}
