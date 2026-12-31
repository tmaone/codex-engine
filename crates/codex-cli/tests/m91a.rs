//! T187 (ORD-183) M9.1 part A — what this order landed and can evidence: the node key in the
//! credential store with a one-step migration from the 0600 file and the typed `E_KEYRING_LOCKED`;
//! the libp2p traversal components with non-local addresses accepted; `net remove`/`net reauth`
//! verified through the existing suite (m90c). The iroh relayed path, roster gossip without sync
//! and remote `node.<alias>.graph.*` are carried (D330) and recorded in `tests/M9.1-A-EXIT.md`.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

fn codex(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> (bool, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_codex"));
    command
        .args(args)
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("CODEX_CONFIG_HOME", home.join(".config/codex"))
        .env("CODEX_STATE_DIR", home.join("state"))
        .env("PATH", "/usr/bin:/bin")
        .env_remove("CODEX_NET_KEYSTORE")
        .env_remove("CODEX_KEYCHAIN_FILE")
        .env_remove("CODEX_IROH_LOCAL")
        .env_remove("CODEX_LIBP2P_LOCAL")
        .env_remove("CODEX_NET_PUBLIC_PROBE");
    for (key, value) in envs {
        command.env(key, value);
    }
    let output = command.output().expect("run codex");
    (
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).to_string(),
        String::from_utf8_lossy(&output.stderr).to_string(),
    )
}

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|error| panic!("bad json: {error}\n{text}"))
}

#[test]
fn an_existing_file_key_migrates_to_the_credential_store_in_one_recorded_step() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let state = home.join("state");
    let keychain = home.join("keychain.json");
    let keychain_str = keychain.display().to_string();
    // 1) a node whose key lives in the 0600 file (CODEX_NET_KEYSTORE=file)
    let (ok, out, err) = codex(
        &home,
        &["net", "init", "alpha", "--json"],
        &[
            ("CODEX_NET_KEYSTORE", "file"),
            ("CODEX_KEYCHAIN_FILE", &keychain_str),
        ],
    );
    assert!(ok, "init file-mode: {out}\n{err}");
    let file_key = state.join("net/node.key");
    assert!(file_key.is_file(), "the 0600 file holds the key");
    let node_before = json(&out)["node"].as_str().unwrap_or("").to_string();
    assert!(!node_before.is_empty(), "{out}");

    // 2) the platform store now answers (the file seam stands in): the next read migrates the key
    let (ok, out, err) = codex(
        &home,
        &["net", "status", "--json"],
        &[("CODEX_KEYCHAIN_FILE", &keychain_str)],
    );
    assert!(ok, "status after migration: {out}\n{err}");
    let status = json(&out);
    assert_eq!(status["keystore"].as_str(), Some("keychain"), "{status}");
    assert_eq!(
        status["meta"]["node_id"].as_str(),
        Some(node_before.as_str()),
        "the migrated key is the same node"
    );
    assert!(!file_key.exists(), "the file key is removed after the move");
    let marker = state.join("net/node.key.migrated.json");
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(&marker).expect("marker")).expect("json");
    assert_eq!(record["migrated"].as_bool(), Some(true), "{record}");
    assert_eq!(record["node"].as_str(), Some(node_before.as_str()));
    assert_eq!(record["from"].as_str(), Some("file (0600 net/node.key)"));
    assert_eq!(record["to"].as_str(), Some("keychain"));
    assert!(keychain.is_file(), "the store holds the key");
    // the key is loaded from the store afterwards (no file needed)
    let (ok, out, _) = codex(
        &home,
        &["net", "status", "--json"],
        &[("CODEX_KEYCHAIN_FILE", &keychain_str)],
    );
    assert!(ok);
    assert_eq!(json(&out)["keystore"].as_str(), Some("keychain"));
}

#[test]
fn a_locked_credential_store_is_the_typed_keyring_locked_error() {
    let dir = tempfile::tempdir().expect("tempdir");
    let home = std::fs::canonicalize(dir.path()).expect("canonical");
    let keychain = home.join("keychain.json");
    let keychain_str = keychain.display().to_string();
    // the file seam's `.locked` marker simulates a locked platform store
    std::fs::write(home.join("keychain.locked"), "").expect("locked marker");
    let (ok, _out, err) = codex(
        &home,
        &["net", "init", "beta", "--json"],
        &[("CODEX_KEYCHAIN_FILE", &keychain_str)],
    );
    assert!(!ok, "a locked store refuses a new key with the typed error");
    assert!(err.contains("E_KEYRING_LOCKED"), "{err}");
    // the file fallback still works when the store is explicitly out of the picture
    let (ok, out, err) = codex(
        &home,
        &["net", "init", "beta", "--json"],
        &[
            ("CODEX_NET_KEYSTORE", "file"),
            ("CODEX_KEYCHAIN_FILE", &keychain_str),
        ],
    );
    assert!(ok, "file fallback: {out}\n{err}");
    assert!(home.join("state/net/node.key").is_file());
}
