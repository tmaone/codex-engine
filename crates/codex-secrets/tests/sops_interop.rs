//! T191 (convergence F) — SOPS interop against the real `sops` binary.
//!
//! The export in `codex_secrets::sops` is SOPS **v3-shaped**, not upstream SOPS: the values are
//! AES-256-GCM under a random data key with AAD `path:<name>`, the data key is wrapped as an age
//! *scrypt passphrase* recipient, and the `sops.age` stanza is a single `ENC[...]` token rather
//! than upstream's `recipient: age1… / enc: |` block. Upstream `sops` has no passphrase recipient
//! at all (its recipients are KMS/GCP/Azure/Vault/age/PGP).
//!
//! This test runs when `sops` is on `PATH` (it is not on the CI runners; the test then prints why
//! it did nothing and passes) and asserts the two facts observed on macOS with sops 3.13.3:
//!
//! 1. `sops --decrypt` of a document from `sops::encrypt` fails — sops finds no recipient it can
//!    unwrap (the scrypt-wrapped key is not a recipient sops knows).
//! 2. `codex_secrets::sops::decrypt` of a document `sops --encrypt --age <key>` wrote fails with a
//!    typed `SecretsError::Export` — the age stanza shape is upstream's, not ours.
//!
//! Closing the gap needs a real recipient (age x25519) on the export side and upstream's
//! `sops.age`/`mac` shapes on both sides; recorded in D0334 as the carried item.

use std::collections::BTreeMap;
use std::process::Command;

use age::secrecy::ExposeSecret;

fn sops_available() -> bool {
    Command::new("sops")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
}

fn sops_version() -> String {
    Command::new("sops")
        .arg("--version")
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_default()
}

#[test]
fn sops_interop_is_recorded_against_the_real_binary() {
    if !sops_available() {
        eprintln!("sops_interop: `sops` is not on PATH — skipped (the gap is recorded in D0334)");
        return;
    }
    let dir = tempfile::tempdir().expect("tempdir");
    eprintln!("sops_interop: {}", sops_version());

    // 1. our export → sops --decrypt
    let mut entries = BTreeMap::new();
    entries.insert("DEMO_TOKEN".to_string(), b"hunter2-value".to_vec());
    let ours = codex_secrets::sops::encrypt("passphrase-demo", &entries).expect("our export");
    let ours_path = dir.path().join("ours.sops.yaml");
    std::fs::write(&ours_path, &ours).expect("write ours");
    let out = Command::new("sops")
        .args(["--decrypt", &ours_path.to_string_lossy()])
        .output()
        .expect("run sops --decrypt");
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    eprintln!(
        "sops --decrypt ours: exit {:?}\n{stderr}",
        out.status.code()
    );
    assert!(
        !out.status.success(),
        "sops unexpectedly decrypted our export — interop would now be real; update D0334"
    );
    assert!(
        stderr.contains("Failed to get the data key"),
        "unexpected sops failure mode: {stderr}"
    );

    // 2. a sops-made age document → our decrypt
    let identity = age::x25519::Identity::generate();
    let recipient = identity.to_public().to_string();
    let identity_path = dir.path().join("age.key");
    std::fs::write(&identity_path, identity.to_string().expose_secret()).expect("write identity");
    let plain_path = dir.path().join("plain.yaml");
    std::fs::write(&plain_path, "DEMO_TOKEN: hunter2-value\n").expect("write plain");
    let encrypt = Command::new("sops")
        .args([
            "--encrypt",
            "--age",
            &recipient,
            "--input-type",
            "yaml",
            "--output-type",
            "yaml",
            &plain_path.to_string_lossy(),
        ])
        .output()
        .expect("run sops --encrypt");
    assert!(
        encrypt.status.success(),
        "sops --encrypt failed: {}",
        String::from_utf8_lossy(&encrypt.stderr)
    );
    let sops_text = String::from_utf8_lossy(&encrypt.stdout).to_string();
    let sops_path = dir.path().join("sops-made.yaml");
    std::fs::write(&sops_path, &sops_text).expect("write sops file");
    eprintln!("sops --encrypt wrote {} bytes", sops_text.len());
    let restored = Command::new("sops")
        .env("SOPS_AGE_KEY_FILE", &identity_path)
        .args(["--decrypt", &sops_path.to_string_lossy()])
        .output()
        .expect("run sops --decrypt on its own file");
    assert!(
        restored.status.success(),
        "sops cannot decrypt its own file: {}",
        String::from_utf8_lossy(&restored.stderr)
    );
    let error = codex_secrets::sops::decrypt("passphrase-demo", &sops_text)
        .expect_err("our decrypt of a sops-made file must fail (recorded gap)");
    eprintln!("our decrypt of a sops file: {error}");
    let message = error.to_string();
    assert!(
        message.contains("SOPS"),
        "the failure should be a typed SOPS export error, got: {message}"
    );
}
