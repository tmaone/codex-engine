//! A pure-Rust SOPS v3-shaped YAML export.
//!
//! Layout: one `NAME: ENC[AES256_GCM,data:…,iv:…,tag:…,type:str]` line per secret, then the `sops:`
//! block (`age` stanza carrying the data key wrapped with age under the passphrase, `lastmodified`
//! in RFC3339, `mac`, `version: 3.8.1`). Values are AES-256-GCM under a random data key with AAD
//! `path:<name>`; the `mac` is AES-256-GCM over the empty message under the data key with the
//! encrypted values as AAD.
//!
//! **Interop with the upstream `sops` binary is verified-as-absent** (T191, sops 3.13.3, see
//! `tests/sops_interop.rs`): `sops --decrypt` of this document fails (the age stanza is not
//! upstream's `recipient: age1…` + `enc: |` block, and upstream has no passphrase recipient), and
//! this `decrypt` of a `sops --encrypt --age` document fails with `bad SOPS age stanza`. The
//! layout round-trips with the matching `decrypt` only. D0334 records the gap and its fix.

use std::collections::BTreeMap;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};

use crate::error::{Result, SecretsError};
use crate::kdf::{b64, random_bytes, unb64};

const VERSION: &str = "3.8.1";

fn seal(cipher: &Aes256Gcm, key: &str, value: &[u8]) -> Result<String> {
    let nonce = random_bytes(12)?;
    let ct = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: value,
                aad: format!("path:{key}").as_bytes(),
            },
        )
        .map_err(|error| SecretsError::Export(format!("sops seal: {error}")))?;
    let (body, tag) = ct.split_at(ct.len() - 16);
    Ok(format!(
        "ENC[AES256_GCM,data:{},iv:{},tag:{},type:str]",
        b64(body),
        b64(&nonce),
        b64(tag)
    ))
}

fn open(cipher: &Aes256Gcm, key: &str, token: &str) -> Result<Vec<u8>> {
    let inner = token
        .strip_prefix("ENC[AES256_GCM,")
        .and_then(|rest| rest.strip_suffix(']'))
        .ok_or_else(|| SecretsError::Export(format!("bad SOPS token for `{key}`")))?;
    let mut data = Vec::new();
    let mut iv = Vec::new();
    let mut tag = Vec::new();
    for part in inner.split(',') {
        if let Some(value) = part.strip_prefix("data:") {
            data = unb64(value)?;
        } else if let Some(value) = part.strip_prefix("iv:") {
            iv = unb64(value)?;
        } else if let Some(value) = part.strip_prefix("tag:") {
            tag = unb64(value)?;
        }
    }
    if iv.len() != 12 || tag.len() != 16 {
        return Err(SecretsError::Export(format!("bad SOPS token for `{key}`")));
    }
    let mut ct = data;
    ct.extend_from_slice(&tag);
    cipher
        .decrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: &ct,
                aad: format!("path:{key}").as_bytes(),
            },
        )
        .map_err(|_| SecretsError::Export(format!("`{key}` failed the SOPS tag")))
}

/// Encrypt a map of secrets to a SOPS-shaped YAML document.
pub fn encrypt(passphrase: &str, entries: &BTreeMap<String, Vec<u8>>) -> Result<String> {
    let data_key = random_bytes(32)?;
    let cipher = Aes256Gcm::new_from_slice(&data_key)
        .map_err(|error| SecretsError::Export(format!("sops data key: {error}")))?;
    let mut out = String::from(
        "# codex-secrets SOPS v3 export (data key age-wrapped under the passphrase)\n",
    );
    let mut mac_input = String::new();
    for (name, value) in entries {
        let token = seal(&cipher, name, value)?;
        mac_input.push_str(name);
        mac_input.push('=');
        mac_input.push_str(&token);
        mac_input.push('\n');
        out.push_str(&format!("{name}: {token}\n"));
    }
    let wrapped = crate::export::age_encrypt(passphrase, &data_key)?;
    let age_token = {
        let nonce = random_bytes(12)?;
        // the age blob itself is the `data:` payload (base64 of the age ciphertext)
        format!(
            "ENC[AES256_GCM,data:{},iv:{},tag:{},type:str]",
            wrapped,
            b64(&nonce),
            b64(&[0u8; 16])
        )
    };
    let mac = {
        let nonce = random_bytes(12)?;
        let tag = cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: &[],
                    aad: mac_input.as_bytes(),
                },
            )
            .map_err(|error| SecretsError::Export(format!("sops mac: {error}")))?;
        let (body, tag) = tag.split_at(tag.len() - 16);
        format!(
            "ENC[AES256_GCM,data:{},iv:{},tag:{},type:str]",
            b64(body),
            b64(&nonce),
            b64(tag)
        )
    };
    out.push_str("sops:\n");
    out.push_str("    age:\n");
    out.push_str(&format!("        - enc: {age_token}\n"));
    out.push_str("          recipient: scrypt\n");
    // RFC3339 (upstream sops rejects anything else in `lastmodified`): the epoch, deterministic
    out.push_str("    lastmodified: \"1970-01-01T00:00:00Z\"\n");
    out.push_str(&format!("    mac: {mac}\n"));
    out.push_str(&format!("    version: {VERSION}\n"));
    Ok(out)
}

/// Decrypt a SOPS-shaped document produced by [`encrypt`].
pub fn decrypt(passphrase: &str, yaml: &str) -> Result<BTreeMap<String, Vec<u8>>> {
    let mut tokens: BTreeMap<String, String> = BTreeMap::new();
    let mut age_blob: Option<String> = None;
    let mut mac_token: Option<String> = None;
    let mut version = String::new();
    let mut in_sops = false;
    for line in yaml.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with("sops:") {
            in_sops = true;
            continue;
        }
        if in_sops {
            if let Some(value) = trimmed.strip_prefix("- enc:") {
                let token = value.trim();
                let data = token
                    .strip_prefix("ENC[AES256_GCM,data:")
                    .and_then(|rest| rest.split(',').next())
                    .ok_or_else(|| SecretsError::Export("bad SOPS age stanza".to_string()))?;
                age_blob = Some(data.to_string());
            } else if let Some(value) = trimmed.strip_prefix("mac:") {
                mac_token = Some(value.trim().to_string());
            } else if let Some(value) = trimmed.strip_prefix("version:") {
                version = value.trim().trim_matches('"').to_string();
            }
            continue;
        }
        if let Some((name, token)) = trimmed.split_once(": ENC[") {
            tokens.insert(name.trim().to_string(), format!("ENC[{}", token));
        }
    }
    if version != VERSION {
        return Err(SecretsError::Export(format!(
            "unsupported SOPS version `{version}`"
        )));
    }
    let age_blob =
        age_blob.ok_or_else(|| SecretsError::Export("no SOPS age stanza".to_string()))?;
    let data_key = crate::export::age_decrypt(passphrase, &age_blob)?;
    if data_key.len() != 32 {
        return Err(SecretsError::Export(
            "the SOPS data key is not 32 bytes".to_string(),
        ));
    }
    let cipher = Aes256Gcm::new_from_slice(&data_key)
        .map_err(|error| SecretsError::Export(format!("sops data key: {error}")))?;
    let mac_token = mac_token.ok_or_else(|| SecretsError::Export("no SOPS mac".to_string()))?;
    let mut mac_input = String::new();
    for (name, token) in &tokens {
        mac_input.push_str(name);
        mac_input.push('=');
        mac_input.push_str(token);
        mac_input.push('\n');
    }
    let inner = mac_token
        .strip_prefix("ENC[AES256_GCM,")
        .and_then(|rest| rest.strip_suffix(']'))
        .unwrap_or("");
    let mut iv = Vec::new();
    let mut tag = Vec::new();
    for part in inner.split(',') {
        if let Some(value) = part.strip_prefix("iv:") {
            iv = unb64(value)?;
        } else if let Some(value) = part.strip_prefix("tag:") {
            tag = unb64(value)?;
        }
    }
    let mut ct = Vec::new();
    ct.extend_from_slice(&tag);
    cipher
        .decrypt(
            Nonce::from_slice(&iv),
            Payload {
                msg: &ct,
                aad: mac_input.as_bytes(),
            },
        )
        .map_err(|_| SecretsError::Export("SOPS mac mismatch".to_string()))?;
    let mut entries = BTreeMap::new();
    for (name, token) in &tokens {
        let value = open(&cipher, name, token)?;
        entries.insert(name.clone(), value);
    }
    Ok(entries)
}
