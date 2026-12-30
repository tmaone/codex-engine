//! Vault round trip, KDF recording, permissions, tamper, recovery, rotation, export/import.

use codex_secrets::export;
use codex_secrets::vault::{self, Vault};
use codex_secrets::{SecretsError, keychain};
use tempfile::TempDir;

fn value(tag: &str) -> String {
    // assembled at runtime: no literal secret-shaped string in the source
    format!("{}-{}-{}", tag, "9f8e7d", "c6b5a4")
}

fn new_vault() -> (TempDir, Vault, codex_secrets::Unlocked, String) {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join(".codex").join(".secrets");
    let (vault, unlocked, phrase) = Vault::init(&path, "pw-one", 1_000).expect("init");
    (dir, vault, unlocked, phrase)
}

#[test]
fn vault_round_trips_init_set_get_list_rm_recover_rotate() {
    let (dir, mut vault, unlocked, phrase) = new_vault();
    let path = vault.path().to_path_buf();
    assert_eq!(phrase.split_whitespace().count(), 12);
    assert!(!vault.has_auto_unlock());

    let token = value("alpha");
    vault
        .set(&unlocked, "HF_TOKEN", &token, 1_010)
        .expect("set");
    vault
        .set(&unlocked, "GITHUB_TOKEN", &value("beta"), 1_011)
        .expect("set");
    assert_eq!(vault.get(&unlocked, "HF_TOKEN").expect("get"), token);
    // the file never holds the plaintext
    let raw = std::fs::read_to_string(&path).expect("read");
    assert!(!raw.contains(&token));
    assert!(!raw.contains("HF_TOKEN\":\"")); // the value, not the name, is the test
    assert!(raw.contains("HF_TOKEN"));
    assert!(raw.contains("argon2id"));
    assert!(raw.contains("\"m\": 65536"));
    assert!(raw.contains("\"t\": 3"));
    assert!(raw.contains("\"p\": 4"));

    // list: metadata only
    let metas = vault.list();
    let names: Vec<&str> = metas.iter().map(|meta| meta.name.as_str()).collect();
    assert_eq!(names, vec!["GITHUB_TOKEN", "HF_TOKEN"]);
    assert!(metas.iter().all(|meta| meta.ciphertext_bytes > 0));
    assert_eq!(metas[1].created_at, 1_010);
    assert_eq!(metas[1].updated_at, 1_010);

    // reopen from disk: the recorded KDF parameters are re-read (no silent weakening)
    let mut reopened = Vault::open(&path).expect("reopen");
    assert_eq!(reopened.kdf_params().m, 65_536);
    assert_eq!(reopened.kdf_params().t, 3);
    assert_eq!(reopened.kdf_params().p, 4);

    // wrong password fails cleanly
    assert_eq!(
        reopened.unlock("not-the-password").expect_err("wrong"),
        SecretsError::WrongPassword
    );
    let again = reopened.unlock("pw-one").expect("unlock");
    assert_eq!(reopened.get(&again, "HF_TOKEN").expect("get"), token);

    // tampered ciphertext fails the AEAD tag
    let raw_doc = std::fs::read_to_string(&path).expect("read");
    let mut parsed: serde_json::Value = serde_json::from_str(&raw_doc).expect("json");
    let cipher = parsed["entries"]["HF_TOKEN"]["ciphertext"]
        .as_str()
        .expect("ciphertext")
        .to_string();
    let mut bytes = cipher.into_bytes();
    let middle = bytes.len() / 2;
    bytes[middle] = if bytes[middle] == b'A' { b'B' } else { b'A' };
    parsed["entries"]["HF_TOKEN"]["ciphertext"] =
        serde_json::Value::String(String::from_utf8(bytes).expect("utf8"));
    std::fs::write(&path, serde_json::to_string_pretty(&parsed).expect("json")).expect("write");
    let tampered = Vault::open(&path).expect("open");
    let unlocked2 = tampered.unlock("pw-one").expect("unlock");
    assert!(matches!(
        tampered.get(&unlocked2, "HF_TOKEN"),
        Err(SecretsError::Crypto(_))
    ));

    // rm
    assert!(reopened.remove("GITHUB_TOKEN").expect("rm"));
    assert!(!reopened.remove("GITHUB_TOKEN").expect("rm"));
    assert_eq!(reopened.list().len(), 1);

    // rotate-password: old fails, new works, the DEK (and so the entry) is unchanged
    reopened
        .rotate_password(&again, "pw-two", None)
        .expect("rotate");
    assert_eq!(
        reopened.unlock("pw-one").expect_err("old"),
        SecretsError::WrongPassword
    );
    let rotated = reopened.unlock("pw-two").expect("unlock");
    assert_eq!(reopened.get(&rotated, "HF_TOKEN").expect("get"), token);

    // recover with the 12-word phrase: new password, existing entries decrypt
    let recovered = reopened.recover(&phrase, "pw-three").expect("recover");
    assert_eq!(reopened.get(&recovered, "HF_TOKEN").expect("get"), token);
    assert!(reopened.unlock("pw-three").is_ok());
    assert_eq!(
        reopened.unlock("pw-two").expect_err("old"),
        SecretsError::WrongPassword
    );
    // a wrong phrase is refused
    assert!(reopened.unlock_recovery("abandon abandon abandon").is_err());

    drop(dir);
}

#[test]
fn auto_unlock_wrap_round_trips_and_survives_rotation() {
    let (_dir, mut vault, unlocked, phrase) = new_vault();
    vault
        .set(&unlocked, "HF_TOKEN", &value("auto"), 2_000)
        .expect("set");
    let key_vec = codex_secrets::kdf::random_bytes(32).expect("key");
    let mut key = [0u8; 32];
    key.copy_from_slice(&key_vec);
    assert_eq!(
        vault.unlock_auto(&key).expect_err("none"),
        SecretsError::NoAutoUnlock
    );
    vault.enable_auto_unlock(&unlocked, &key).expect("enable");
    assert!(vault.has_auto_unlock());
    let via_auto = vault.unlock_auto(&key).expect("auto");
    assert_eq!(
        vault.get(&via_auto, "HF_TOKEN").expect("get"),
        value("auto")
    );
    // a different key does not unwrap
    assert_eq!(
        vault.unlock_auto(&[7u8; 32]).expect_err("wrong key"),
        SecretsError::WrongPassword
    );
    // rotate-password leaves the auto-unlock and recovery wraps intact
    vault
        .rotate_password(&unlocked, "pw-new", None)
        .expect("rotate");
    assert!(vault.unlock_auto(&key).is_ok());
    let recovered = vault.unlock_recovery(&phrase).expect("recovery");
    assert_eq!(
        vault.get(&recovered, "HF_TOKEN").expect("get"),
        value("auto")
    );
    // disable drops the wrap
    assert!(vault.disable_auto_unlock().expect("disable"));
    assert_eq!(
        vault.unlock_auto(&key).expect_err("gone"),
        SecretsError::NoAutoUnlock
    );
}

#[test]
fn permissions_are_enforced_and_tightened() {
    let (_dir, mut vault, unlocked, _phrase) = new_vault();
    let path = vault.path().to_path_buf();
    use std::os::unix::fs::PermissionsExt;
    let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    let parent_mode = std::fs::metadata(path.parent().expect("parent"))
        .expect("meta")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(parent_mode, 0o700);
    // a group-readable vault is refused on open
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    match Vault::open(&path) {
        Err(SecretsError::Perms(message)) => assert!(message.contains("refusing"), "{message}"),
        other => panic!("expected a permission refusal, got {other:?}"),
    }
    // saving again fixes the mode through the atomic write
    vault
        .set(&unlocked, "HF_TOKEN", &value("perm"), 3_000)
        .expect("set");
    let mode = std::fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600);
    // bad names are refused before any write
    assert_eq!(
        vault
            .set(&unlocked, "lower-case", "x", 3_001)
            .expect_err("name"),
        SecretsError::BadName("lower-case".to_string())
    );
}

#[test]
fn export_import_round_trip_age_sops_and_json() {
    let (_dir, mut vault, unlocked, _phrase) = new_vault();
    let a = value("alpha");
    let b = value("beta");
    vault.set(&unlocked, "HF_TOKEN", &a, 10).expect("set");
    vault.set(&unlocked, "GITHUB_TOKEN", &b, 11).expect("set");

    // age
    let age_bytes = export::export_age(&unlocked, &vault, "export-pass").expect("age export");
    assert!(!String::from_utf8_lossy(&age_bytes).contains(&a));
    let (_dir2, mut target, unlocked2, _phrase2) = new_vault();
    let count = export::import_age(&mut target, &unlocked2, &age_bytes, "export-pass", 20)
        .expect("age import");
    assert_eq!(count, 2);
    assert_eq!(target.get(&unlocked2, "HF_TOKEN").expect("get"), a);
    assert_eq!(target.get(&unlocked2, "GITHUB_TOKEN").expect("get"), b);
    // a wrong passphrase does not decrypt
    assert!(export::import_age(&mut target, &unlocked2, &age_bytes, "wrong", 21).is_err());

    // sops
    let yaml = export::export_sops(&unlocked, &vault, "sops-pass").expect("sops export");
    assert!(yaml.contains("ENC[AES256_GCM,data:"));
    assert!(yaml.contains("version: 3.8.1"));
    assert!(!yaml.contains(&a));
    let (_dir3, mut target3, unlocked3, _p3) = new_vault();
    let count =
        export::import_sops(&mut target3, &unlocked3, &yaml, "sops-pass", 30).expect("sops import");
    assert_eq!(count, 2);
    assert_eq!(target3.get(&unlocked3, "GITHUB_TOKEN").expect("get"), b);
    // tampering a value breaks the tag (flip one ciphertext byte of the HF_TOKEN line)
    let tampered = yaml
        .lines()
        .map(|line_text| {
            if let Some(rest) = line_text.strip_prefix("HF_TOKEN: ENC[AES256_GCM,data:") {
                let mut chars: Vec<char> = rest.chars().collect();
                if let Some(first) = chars.first_mut() {
                    *first = if *first == 'A' { 'B' } else { 'A' };
                }
                format!(
                    "HF_TOKEN: ENC[AES256_GCM,data:{}",
                    chars.into_iter().collect::<String>()
                )
            } else {
                line_text.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert_ne!(tampered, yaml);
    assert!(export::import_sops(&mut target3, &unlocked3, &tampered, "sops-pass", 31).is_err());

    // json (plaintext, documented)
    let json_text = export::export_json(&unlocked, &vault).expect("json export");
    assert!(json_text.contains(&a));
    let (_dir4, mut target4, unlocked4, _p4) = new_vault();
    let count = export::import_json(&mut target4, &unlocked4, &json_text, 40).expect("json import");
    assert_eq!(count, 2);
    assert_eq!(target4.get(&unlocked4, "HF_TOKEN").expect("get"), a);
}

#[test]
fn the_keychain_verdict_constants_are_stable() {
    assert_eq!(keychain::VAULT_SERVICE, "dev.codex.engine.vault");
    assert_eq!(keychain::VAULT_ACCOUNT, "vault");
    assert_eq!(vault::VAULT_VERSION, 1);
}
